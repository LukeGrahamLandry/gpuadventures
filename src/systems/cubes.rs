use nalgebra::{Unit, UnitQuaternion, Vector3};

use engine::objects::{ObjectInstanceId, ObjectTypeId};
use engine::render::{FrameRenderContext, Instance, RenderSystem};
use engine::window::WindowContext;

pub(crate) struct CubesSystem {
    instances: Vec<ObjectInstanceId>,
    model: ObjectTypeId,
}

const NUM_INSTANCES_PER_ROW: u32 = 10;
const SPACE_BETWEEN: f32 = 5.0;

impl CubesSystem {
    pub(crate) fn new(ctx: &mut WindowContext, renderer: &mut RenderSystem) -> Self {
        let model = ctx.load_model("cube.obj", env!("OUT_DIR"), &renderer.texture_bind_group_layout);
        let model = renderer.objects.add_model(ctx, model);

        let instances = (0..NUM_INSTANCES_PER_ROW).flat_map(|z| {
            (0..NUM_INSTANCES_PER_ROW).map(move |x| {
                let x = SPACE_BETWEEN * (x as f32 - NUM_INSTANCES_PER_ROW as f32 / 2.0);
                let z = SPACE_BETWEEN * (z as f32 - NUM_INSTANCES_PER_ROW as f32 / 2.0);
                let y = 0.0;

                let position: Vector3<f32> = Vector3::new(x, y,  z);

                let rotation = if position.norm() == 0.0 {
                    // this is needed so an object at (0, 0, 0) won't get scaled to zero
                    // as Quaternions can effect scale if they're not created correctly
                    UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 0.0, 1.0)), 0.0)
                } else {
                    UnitQuaternion::from_axis_angle(&Unit::new_normalize(position), (45.0_f32).to_radians())
                };

                Instance {
                    position: position.to_homogeneous(),
                    rotation: rotation.to_homogeneous(),
                    scale: 1.0
                }
            })
        }).map(|inst| {
            renderer.objects.add_instance(model, inst)
        }).collect::<Vec<_>>();


        CubesSystem {
            model,
            instances,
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
