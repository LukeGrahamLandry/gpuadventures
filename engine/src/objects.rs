use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use crate::collections::buffer_vec::BufferVec;
use crate::render::{FrameRenderContext, Instance, InstanceRaw};
use crate::resources::ModelId;
use crate::window::WindowContext;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ObjectInstanceId(ModelId, u64);

/// Does instanced rendering to efficiently render the same model many times in one scene with different transforms.
pub struct WorldObjectSystem {
    objects: HashMap<ModelId, ObjectInstances>,
    ctx: Rc<WindowContext>
}

struct ObjectInstances {
    model_id: ModelId,
    indexes: HashMap<ObjectInstanceId, usize>,
    buffer: BufferVec<Instance, InstanceRaw>
}

impl WorldObjectSystem {
    pub fn new(ctx: Rc<WindowContext>) -> WorldObjectSystem {
        WorldObjectSystem {
            objects: HashMap::new(),
            ctx
        }
    }

    pub fn add_instance(&mut self, model_id: ModelId, instance: Instance) -> ObjectInstanceId {
        let id = ObjectInstanceId(model_id, fastrand::u64(0..u64::MAX));
        let objects = self.objects.get_mut(&model_id);
        let objects = match objects {
            None => {
                let buffer = BufferVec::new(self.ctx.clone(), vec![], wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST);
                self.objects.insert(model_id, ObjectInstances {
                    model_id,
                    indexes: Default::default(),
                    buffer
                });
                self.objects.get_mut(&model_id).unwrap()

            }
            Some(objects) => {
                objects
            }
        };

        objects.buffer.push(instance);
        objects.indexes.insert(id, objects.buffer.len());

        id
    }

    pub fn get_instance(&self, id: ObjectInstanceId) -> &Instance {
        let objects = self.objects.get(&id.0).unwrap();
        let index = *objects.indexes.get(&id).unwrap();
        objects.buffer.get(index)
    }

    pub fn swap_instance(&mut self, id: ObjectInstanceId, instance: Instance) {
        let objects = self.objects.get_mut(&id.0).unwrap();
        let index = *objects.indexes.get(&id).unwrap();
        objects.buffer.set(index, instance);
    }

    pub fn modify<F>(&mut self, id: ObjectInstanceId, action: F) where F: FnOnce(&mut Instance) {
        let objects = self.objects.get_mut(&id.0).unwrap();
        let index = *objects.indexes.get(&id).unwrap();
        objects.buffer.modify(index, action);
    }

    pub fn remove_instance(&mut self, id: ObjectInstanceId) -> Option<Instance> {
        let objects = self.objects.get_mut(&id.0).unwrap();
        // need to change all the indexes
        todo!()
    }

    /// Must be called once per frame before render.
    pub fn update(&mut self) {
        for instances in self.objects.values_mut() {
            // render always calls buffer_slice so dont care if it resized.
            let _ = instances.buffer.update();
            debug_assert_eq!(instances.indexes.len(), instances.buffer.len());
        }
    }

    /// Draws all objects to the frame.
    pub fn render<'f>(&'f self, frame: &mut FrameRenderContext<'f>){
        // TODO: let model set custom render pipeline for unique shaders
        frame.render_pass.set_pipeline(&frame.renderer.render_pipeline);
        for instances in self.objects.values() {
            if !instances.buffer.is_empty() {
                frame.draw_instanced(instances.model_id, instances.buffer.buffer_slice(), instances.buffer.len());
            }
        }
    }
}
