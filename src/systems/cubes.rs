use std::f32::consts::FRAC_PI_4;
use nalgebra::{Unit, UnitQuaternion, Vector3};

use engine::objects::{ObjectInstanceId};
use engine::render::{Instance, RenderSystem};
use engine::window::WindowContext;

pub(crate) struct CubesSystem {
    instances: Vec<ObjectInstanceId>
}

impl CubesSystem {
    pub(crate) fn new(ctx: &mut WindowContext, renderer: &mut RenderSystem) -> Self {
        let model = renderer.load_model(ctx, "cube.obj", env!("OUT_DIR"));

        let gap = 5.0;
        let count = 10;
        let mut instances = Vec::with_capacity(count * count);
        for z in 0..count {
            for x in 0..count {
                let x = gap * (x as f32 - count as f32 / 2.0);
                let z = gap * (z as f32 - count as f32 / 2.0);
                let y = 0.0;

                let position: Vector3<f32> = Vector3::new(x, y, z);
                let rotation = UnitQuaternion::from_axis_angle(&Unit::new_normalize(position), FRAC_PI_4);

                let inst = Instance {
                    position: position.to_homogeneous(),
                    rotation: rotation.to_homogeneous(),
                    scale: 1.0
                };

                instances.push(renderer.objects.add_instance(ctx, model, inst));
            }
        }

        CubesSystem {
            instances
        }
    }

    pub(crate) fn update(&mut self, renderer: &mut RenderSystem) {
        let frame_rot = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)), 0.01).to_homogeneous();
        for (i, id) in self.instances.iter().enumerate() {
            if i % 2 == 0 {
                renderer.objects.update_instance(*id, |inst| {
                    inst.rotation *= frame_rot;
                });
            }
        }
    }
}
