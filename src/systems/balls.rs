use nalgebra::{Matrix4, Point4, Vector4};
use wgpu::{Buffer, RenderPass};
use winit::event::{KeyboardInput, VirtualKeyCode, WindowEvent};
use crate::model::{Model, ModelInstanceGroup};
use crate::pipeline::BufferSendRaw;
use crate::render::{FrameRenderContext, InstanceRaw, RenderSystem};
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
    pub(crate) balls_buffer: Buffer,
    models: ModelInstanceGroup,
}

impl BallsSystem {
    pub fn new(ctx: &mut WindowContext, renderer: &RenderSystem) -> Self {
        let empty_ball = Ball {
            position: [0.0, 0.0, 0.0, 0.0],
            velocity: [0.0, 0.0, 0.0, 0.0],
            radius: [0.0, 0.0, 0.0, 0.0],
        };

        let mut balls: Vec<Ball> = (0..50).map(|i| empty_ball).collect();

        balls[0] = Ball {
            position: [5.0, 25.0, 5.0, 1.0],
            velocity: [0.0, 1.0, 0.0, 0.0],
            radius: [5.0, 1.0, 0.0, 0.0],
        };

        let balls_data = BallsSystem::balls_to_instances(&balls);

        let instance_buffer = ctx.buffer_init(
            "balls instances", &balls_data,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
        );

        let balls_buffer = ctx.buffer_init(
            "boids balls", &balls,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );

        let models = ModelInstanceGroup {
            model: ctx.load_model("cube.obj", &renderer.texture_bind_group_layout),
            instance_count: balls.len(),
            instance_buffer,
        };

        BallsSystem {
            balls,
            balls_buffer,
            models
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

        let balls_data = BallsSystem::balls_to_instances(&self.balls);
        ctx.write_buffer(&self.models.instance_buffer, &balls_data);
    }

    pub fn render<'f>(&'f mut self, frame: &mut FrameRenderContext<'f>) {
        frame.render_pass.set_pipeline(&frame.renderer.render_pipeline);
        frame.draw_models(&self.models);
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
