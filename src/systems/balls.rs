use nalgebra::{Matrix4, Point4, Vector3, Vector4};
use wgpu::{Buffer, RenderPass};
use winit::event::{KeyboardInput, VirtualKeyCode, WindowEvent};
use crate::controller::CameraPerspective;
use crate::model::{Model, ModelInstanceGroup};
use crate::pipeline::BufferSendRaw;
use crate::render::{FrameRenderContext, Instance, InstanceRaw, RenderSystem};
use crate::window::{App, WindowContext};

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct Ball {
    position: [f32; 4],
    velocity: [f32; 4],
    radius: f32,
    is_active: i32,  // 0 or 1
    _extra: [i32; 2]
}

impl BufferSendRaw for Ball {
    const ATTRIBS: Option<&'static [wgpu::VertexAttribute]> = None;
}


pub(crate) struct BallsSystem {
    balls: Vec<Ball>,
    pub(crate) balls_buffer: Buffer,
    models: ModelInstanceGroup,
}

impl BallsSystem {
    pub fn new(ctx: &mut WindowContext, renderer: &RenderSystem) -> Self {
        let empty_ball = Ball {
            position: [0.0, -1000.0, 0.0, 0.0],
            velocity: [0.0, 0.0, 0.0, 0.0],
            radius: 0.0,
            is_active: 0,
            _extra: [0, 0]
        };

        let mut balls: Vec<Ball> = (0..50).map(|i| empty_ball).collect();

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

    pub fn handle_window_event(&mut self, ctx: &mut WindowContext, camera: &CameraPerspective, event: &WindowEvent) -> bool {
        let my_pos = camera.position().to_homogeneous();
        let facing = camera.facing().normalize();

        let mut new_ball = Ball {
            position: my_pos.into(),
            velocity: facing.to_homogeneous().into(),
            radius: 25.0,
            is_active: 1,
            _extra: [0, 0]
        };

        if let WindowEvent::KeyboardInput {
            input: KeyboardInput {
                virtual_keycode: Some(keycode),
                ..
            },
            ..
        } = event {
            if keycode == &VirtualKeyCode::B {
                self.balls[0] = new_ball;
            }
            if keycode == &VirtualKeyCode::N {
                new_ball.radius *= -1.0;
                self.balls[0] = new_ball;
            }
        }

        false
    }

    pub fn update(&mut self, ctx: &mut WindowContext) {
        self.balls.iter_mut().for_each(|ball| {
            if ball.is_active == 0 {
                return;
            }

            let mut pos = Point4::from(ball.position);
            let mut velocity = Vector4::from(ball.velocity);

            let gravity = -0.01;
            // velocity.y += gravity;
            pos += velocity;

            if pos.y < -50.0 {
                ball.is_active = 0;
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
        let far_away = Matrix4::new_translation(&Vector3::new(0.0, -100.0, 0.0));
        balls.iter().map(|ball| {
            if ball.is_active != 0 {
                let position = Vector3::new(ball.position[0], ball.position[1], ball.position[2]);
                let transform = Matrix4::new_translation(&position);
                InstanceRaw {
                    transform: transform.into()
                }
            } else {
                InstanceRaw {
                    transform: far_away.into()
                }
            }
        }).collect()
    }
}
