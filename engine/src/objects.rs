use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use crate::collections::buffer_vec::BufferVec;
use crate::render::{FrameRenderContext, Instance, InstanceRaw};
use crate::resources::ModelId;
use crate::window::WindowContext;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ObjectInstanceId(ModelId, u64);

/// Does instanced rendering to efficiently render the same model many times in one scene with different transforms.
#[derive(Default)]
pub struct WorldObjectSystem {
    objects: HashMap<ModelId, ObjectInstances>
}

struct ObjectInstances {
    model_id: ModelId,
    instances: HashMap<ObjectInstanceId, Instance>,
    buffer: BufferVec<Instance, InstanceRaw>,
    dirty: HashSet<ObjectInstanceId>,  // instances that have changed
    lowest_removed: Option<usize>,  // any indexes higher than this are invalid now
    raw_indexes: HashMap<ObjectInstanceId, usize>,  // indexes into raw_data, so it can be updated in place
    had_remove: bool,
    not_dirty: Cell<bool>
}

impl WorldObjectSystem {
    pub fn new() -> WorldObjectSystem {
        WorldObjectSystem {
            objects: HashMap::new()
        }
    }

    pub fn add_instance(&mut self, ctx: &mut WindowContext, model_id: ModelId, instance: Instance) -> ObjectInstanceId {
        let id = ObjectInstanceId(model_id, fastrand::u64(0..u64::MAX));
        let objects = self.objects.get_mut(&model_id);
        let objects = match objects {
            None => {
                let buffer = BufferVec::new(ctx, vec![], wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST);
                self.objects.insert(model_id, ObjectInstances {
                    model_id,
                    instances: Default::default(),
                    dirty: Default::default(),
                    lowest_removed: None,
                    raw_indexes: Default::default(),
                    buffer,
                    not_dirty: Default::default(),
                    had_remove: false
                });
                self.objects.get_mut(&model_id).unwrap()

            }
            Some(objects) => {
                objects
            }
        };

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
    pub fn update(&mut self, ctx: &mut WindowContext) {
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

impl ObjectInstances {
    fn render<'f>(&'f self, frame: &mut FrameRenderContext<'f>){
        debug_assert!(self.not_dirty.get());  // didnt call update_buffer
        if !self.buffer.is_empty() {
            frame.draw_instanced(self.model_id, self.buffer.buffer_slice(), self.buffer.len());
        }
    }

    // TODO: be less dumb
    fn update(&mut self, ctx: &mut WindowContext) {
        if !self.not_dirty.get() {
            self.buffer.clear();
            for inst in self.instances.values() {
                let _ = self.buffer.push(ctx, inst.clone());
            }
            self.not_dirty.set(true);
        }

        debug_assert_eq!(self.instances.len(), self.buffer.len());
    }

    fn set_dirty(&self) {
        self.not_dirty.set(false);
    }
}
