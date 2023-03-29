use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use wgpu::BufferAddress;
use crate::model::{Model, ModelInstanceGroup};
use crate::pipeline::{AsBufferSend, BufferSendRaw};
use crate::render::{FrameRenderContext, Instance, InstanceRaw};
use crate::window::WindowContext;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ObjectTypeId(u64);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ObjectInstanceId(ObjectTypeId, u64);

pub struct ObjectTypeData {
    pub model: Model
}

/// Does instanced rendering to efficiently render the same model many times in one scene with different transforms.
#[derive(Default)]
pub struct WorldObjectSystem {
    objects: HashMap<ObjectTypeId, ObjectInstances>
}

struct ObjectInstances {
    instances: HashMap<ObjectInstanceId, Instance>,
    dirty: HashSet<ObjectInstanceId>,  // instances that have changed
    lowest_removed: Option<usize>,  // any indexes higher than this are invalid now
    raw_indexes: HashMap<ObjectInstanceId, usize>,  // indexes into raw_data, so it can be updated in place
    raw_data: Vec<InstanceRaw>,  // TODO: this is redundant. since im tracking the indexes anyway, i should just write to the buffer directly from self.instances
    buffer: ModelInstanceGroup,  // a handle to the instance data on the gpu
    buffer_capacity: usize,
    had_remove: bool,
    not_dirty: Cell<bool>
}

impl WorldObjectSystem {
    pub fn new() -> WorldObjectSystem {
        WorldObjectSystem {
            objects: HashMap::new()
        }
    }

    pub fn add_model(&mut self, ctx: &WindowContext, model: Model) -> ObjectTypeId {
        let id = ObjectTypeId(fastrand::u64(0..u64::MAX));
        self.objects.insert(id, ObjectInstances {
            instances: Default::default(),
            dirty: Default::default(),
            lowest_removed: None,
            raw_indexes: Default::default(),
            raw_data: vec![],
            buffer: ModelInstanceGroup {
                model,
                instance_count: 0,
                instance_buffer: ctx.buffer_init("first objects", &InstanceRaw::default(), wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST),
            },
            buffer_capacity: 1,
            not_dirty: Default::default(),
            had_remove: false
        });

        id
    }

    // these unwraps are safe because i don't let you delete object models
    // and the only way to get an ObjectTypeId is from add
    pub fn add_instance(&mut self, model_id: ObjectTypeId, instance: Instance) -> ObjectInstanceId {
        let id = ObjectInstanceId(model_id, fastrand::u64(0..u64::MAX));
        let objects = self.objects.get_mut(&model_id).unwrap();
        objects.instances.insert(id, instance);
        objects.dirty.insert(id);
        objects.set_dirty();
        id
    }

    pub fn get_instance(&self, id: ObjectInstanceId) -> &Instance {
        let objects = self.objects.get(&id.0).unwrap();
        objects.instances.get(&id).unwrap()
    }

    pub fn swap_instance(&mut self, id: ObjectInstanceId, instance: Instance) {
        let objects = self.objects.get_mut(&id.0).unwrap();
        objects.instances.insert(id, instance);
        objects.dirty.insert(id);
        objects.set_dirty();
    }

    pub fn update_instance<F>(&mut self, id: ObjectInstanceId, action: F) where F: FnOnce(&mut Instance) {
        let objects = self.objects.get_mut(&id.0).unwrap();
        let instance = objects.instances.get_mut(&id).unwrap();
        action(instance);
        objects.dirty.insert(id);
        objects.set_dirty();
    }

    pub fn remove_instance(&mut self, id: ObjectInstanceId) -> Option<Instance> {
        let objects = self.objects.get_mut(&id.0).unwrap();
        let found = objects.instances.remove(&id);

        match found {
            None => {}
            Some(_) => {
                objects.had_remove = true;
                objects.set_dirty();
            }
        }

        found
    }

    /// Must be called once per frame before render.
    pub fn update(&mut self, ctx: &WindowContext) {
        for instances in self.objects.values_mut() {
            instances.update(ctx);
        }
    }

    /// Draws all objects to the frame.
    pub fn render<'f>(&'f self, frame: &mut FrameRenderContext<'f>){
        // TODO: let model set custom render pipeline for unique shaders
        frame.render_pass.set_pipeline(&frame.renderer.render_pipeline);
        for instances in self.objects.values() {
            instances.render(frame);
        }
    }
}

// TODO: abstract out a generic buffer array list
impl ObjectInstances {
    fn render<'f>(&'f self, frame: &mut FrameRenderContext<'f>){
        debug_assert!(self.not_dirty.get());  // didnt call update_buffer

        if self.buffer.instance_count > 0 {
            frame.draw_models(&self.buffer);
        }
    }

    fn update(&mut self, ctx: &WindowContext) {
        // TODO: be less insane
        if self.had_remove {
            self.remake_buffer(ctx);
        } else {
            self.update_buffer(ctx);
        }
        self.not_dirty.set(true);

        debug_assert_eq!(self.instances.len(), self.raw_data.len());
        debug_assert_eq!(self.instances.len(), self.raw_indexes.len());
    }

    fn update_buffer(&mut self, ctx: &WindowContext) {
        let dirty = { self.dirty.clone() };
        for id in dirty.iter() {
            let index = self.raw_indexes.get(id);
            let instance = self.instances.get(id).unwrap();  // will throw if it was removed
            let instance = instance.as_raw();
            match index {
                None => {  // the object was added this frame
                    let index = self.raw_data.len();
                    self.raw_indexes.insert(*id, index);
                    self.append_to_buffer(ctx, instance);
                }
                Some(index) => {  // the object was updated
                    self.raw_data[*index] = instance;
                    self.write_buffer_slot(ctx, *index);
                }
            }
        }
        self.dirty.clear();
    }

    /// Recreates all cached information from self.instances
    fn remake_buffer(&mut self, ctx: &WindowContext){
        self.raw_data.clear();
        self.raw_indexes.clear();
        self.had_remove = false;
        self.dirty.clear();
        for (i, (id, inst)) in self.instances.iter().enumerate() {
            self.raw_data.push(inst.as_raw());
            self.raw_indexes.insert(*id, i);
        }

        self.buffer.instance_count = self.instances.len();
        self.resize_buffer(ctx, self.instances.len());
    }

    /// Creates a new larger buffer and writes everything from self.raw_data
    fn resize_buffer(&mut self, ctx: &WindowContext, additional_space: usize) {
        let mut empty_half: Vec<InstanceRaw> = (0..additional_space).map(|_| InstanceRaw::default()).collect();
        let mut initial_contents = self.raw_data.clone();
        initial_contents.append(&mut empty_half);
        let new_buffer = ctx.buffer_init("objects", &initial_contents, self.buffer.instance_buffer.usage());
        self.buffer_capacity = initial_contents.len();
        self.buffer.instance_buffer = new_buffer;

        debug_assert_eq!(self.buffer.instance_buffer.size() as usize, self.buffer_capacity * size_of::<InstanceRaw>());  // incorrectly resized
    }

    fn append_to_buffer(&mut self, ctx: &WindowContext, data: InstanceRaw) {
        if self.raw_data.len() >= self.buffer_capacity {
            // no more room in the buffer so resize it
            self.resize_buffer(ctx, self.buffer_capacity.max(8));
        }

        self.raw_data.push(data);
        self.buffer.instance_count += 1;
        self.write_buffer_slot(ctx, self.raw_data.len() - 1);

        debug_assert_eq!(self.buffer.instance_count, self.raw_data.len());  // miscounting how many are in buffer
        debug_assert!(self.buffer.instance_count <= self.buffer_capacity);  // failed to resize
    }

    fn write_buffer_slot(&mut self, ctx: &WindowContext, index: usize) {
        debug_assert!(index < self.buffer.instance_count);  // calling write to append
        let offset = size_of::<InstanceRaw>() * index;
        ctx.queue.write_buffer(&self.buffer.instance_buffer, offset as BufferAddress, self.raw_data[index].as_buffer_bytes());
    }

    fn set_dirty(&self) {
        self.not_dirty.set(false);
    }
}
