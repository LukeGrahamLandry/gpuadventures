use nalgebra::{Matrix4, Point4, Vector4};
use wgpu::{Buffer, RenderPass};
use winit::event::{KeyboardInput, VirtualKeyCode, WindowEvent};
use crate::model::Model;
use crate::pipeline::BufferSendRaw;
use crate::render::{InstanceRaw, RenderSystem};
use crate::systems::camera::FullCamera;
use crate::window::{App, WindowContext};

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct Ball {
    position: [f32; 4],
    velocity: [f32; 4],
    radius: [f32; 4]
}

impl BufferSendRaw for Ball {
    const ATTRIBS: &'static [wgpu::VertexAttribute] =
        &wgpu::vertex_attr_array![5 => Float32x4, 6=> Float32x4, 7 => Float32x4];
}


pub(crate) struct BallsSystem {
    balls: Vec<Ball>,
    balls_instance_buffer: Buffer,
    pub(crate) balls_buffer: Buffer,
    obj_model: Model,
}

impl BallsSystem {
    pub fn new(ctx: &mut WindowContext, renderer: &RenderSystem) -> Self {
        let obj_model = ctx.load_model("cube.obj", &renderer.texture_bind_group_layout);

        let empty_ball = Ball {
            position: [0.0, 0.0, 0.0, 0.0],
            velocity: [0.0, 0.0, 0.0, 0.0],
            radius: [0.0, 0.0, 0.0, 0.0],
        };

        let mut balls: Vec<Ball> = (0..50).into_iter().map(|i| empty_ball).collect();

        balls[0] = Ball {
            position: [5.0, 25.0, 5.0, 1.0],
            velocity: [0.0, 1.0, 0.0, 0.0],
            radius: [5.0, 1.0, 0.0, 0.0],
        };

        let balls_data = BallsSystem::balls_to_instances(&balls);

        let balls_instance_buffer = ctx.buffer_init(
            "balls instances", &balls_data,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
        );

        let balls_buffer = ctx.buffer_init(
            "boids balls", &balls,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );

        BallsSystem {
            balls,
            balls_instance_buffer,
            balls_buffer,
            obj_model
        }
    }

    pub fn handle_window_event(&mut self, ctx: &mut WindowContext, camera: &FullCamera, event: &WindowEvent) -> bool {
        let my_pos = camera.camera.position.to_homogeneous();
        // let my_pos = (self.camera.projection.calc_matrix().try_inverse().unwrap().transform_point(&Point3::origin())).to_homogeneous();
        let facing = camera.camera.facing().normalize();

        if let WindowEvent::KeyboardInput {
            input: KeyboardInput {
                virtual_keycode: Some(keycode),
                ..
            },
            ..
        } = event {
            if keycode == &VirtualKeyCode::B {
                self.balls[0] = Ball {
                    position: my_pos.into(),
                    velocity: facing.to_homogeneous().into(),
                    radius: [25.0, 1.0, 0.0, 0.0],
                };
            }
            if keycode == &VirtualKeyCode::N {
                self.balls[0] = Ball {
                    position: my_pos.into(),
                    velocity: facing.to_homogeneous().into(),
                    radius: [-25.0, 1.0, 0.0, 0.0],
                };
            }
        }

        false
    }

    pub fn update(&mut self, ctx: &mut WindowContext) {
        self.balls.iter_mut().for_each(|ball| {
            if ball.radius[1] == 0.0 {
                return;
            }

            let mut pos = Point4::from(ball.position);
            let mut velocity = Vector4::from(ball.velocity);

            let gravity = -0.01;
            // velocity.y += gravity;
            pos += velocity;

            if pos.y < -50.0 {
                ball.radius[1] = 0.0;
            }

            ball.position = pos.into();
            ball.velocity = velocity.into();
        });

        ctx.write_buffer(&self.balls_buffer, &self.balls);
    }

    pub fn render<'app>(&'app mut self, ctx: &WindowContext, render_pass: &mut RenderPass<'app>, renderer: &'app RenderSystem) {
        let balls_data = BallsSystem::balls_to_instances(&self.balls);
        ctx.write_buffer(&self.balls_instance_buffer, &balls_data);
        render_pass.set_vertex_buffer(1, self.balls_instance_buffer.slice(..));
        self.obj_model.draw_instanced(render_pass, 0..balls_data.len() as _, &renderer.camera.camera_bind_group, &renderer.lights_bind_group);
    }

    fn balls_to_instances(balls: &[Ball]) -> Vec<InstanceRaw> {
        balls.iter().map(|ball| {
            InstanceRaw {
                translate: if ball.radius[1] != 0.0 { [ball.position[0], ball.position[1], ball.position[2], 0.0] } else { [0.0, -50.0, 0.0, 0.0] },
                rotate: Matrix4::identity().into(),
            }
        }).collect()
    }
}
