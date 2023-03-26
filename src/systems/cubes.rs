use nalgebra::{Unit, UnitQuaternion, Vector3};
use wgpu::{RenderPass, SurfaceError};
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, WindowEvent};
use crate::model::Model;
use crate::pipeline::AsBufferSend;
use crate::render::{Instance, RenderSystem};
use crate::window::{App, WindowContext};

pub(crate) struct CubesSystem {
    instances: Vec<Instance>,
    instance_buffer: wgpu::Buffer,
    obj_model: Model,
}

const NUM_INSTANCES_PER_ROW: u32 = 10;
const SPACE_BETWEEN: f32 = 5.0;

impl CubesSystem {
    pub(crate)  fn new(ctx: &mut WindowContext, renderer: &RenderSystem) -> Self {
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
                }
            })
        }).collect::<Vec<_>>();

        let instance_buffer = ctx.buffer_init(
            "Instance", &instances.as_raw(),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
        );

        let obj_model = ctx.load_model("cube.obj", &renderer.texture_bind_group_layout);

        CubesSystem {
            instances,
            instance_buffer,
            obj_model
        }
    }

    pub(crate) fn update(&mut self, ctx: &mut WindowContext) {
        let frame_rot = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)), 0.01).to_homogeneous();
        let instance_data = self.instances.iter_mut().enumerate().map(|(i, inst) | {
            // let frame_shift = Vector4::new(0.0, if self.ctx.timer.frame_count / ((i as i32) + 1) % 2 == 0 { 0.01 } else { -0.01 }, 0.0, 0.0);
            if i % 2 == 0 {
                inst.rotation *= frame_rot;
            }
            // inst.position -= frame_shift;
            inst.as_raw()
        }).collect::<Vec<_>>();

        ctx.write_buffer(&self.instance_buffer, &instance_data);
    }

    pub(crate) fn render<'app>(&'app mut self, renderer: &'app RenderSystem, render_pass: &mut RenderPass<'app>) {
        render_pass.set_pipeline(&renderer.render_pipeline);
        render_pass.set_bind_group(2, &renderer.lights_bind_group, &[]);
        render_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        self.obj_model.draw_instanced(render_pass, 0..self.instances.len() as _, &renderer.camera.camera_bind_group, &renderer.lights_bind_group);
    }
}
