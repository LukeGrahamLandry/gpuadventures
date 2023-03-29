use nalgebra::{Point4, Vector4};
use winit::event::{KeyboardInput, VirtualKeyCode, WindowEvent};
use engine::collections::buffer_vec::BufferVec;
use engine::collections::BufferSendRaw;

use engine::controller::CameraPerspective;
use engine::objects::ObjectInstanceId;
use engine::render::{Instance, RenderSystem};
use engine::window::WindowContext;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Ball {
    position: [f32; 4],
    velocity: [f32; 4],
    radius: f32,
    is_active: i32,  // 0 or 1
    _extra: [i32; 2]
}

impl BufferSendRaw for Ball {
    const ATTRIBS: Option<&'static [wgpu::VertexAttribute]> = None;
}

impl Ball {
    fn as_instance(&self) -> Instance {
        if self.is_active != 0 {
            Instance {
                position: Vector4::new(self.position[0], self.position[1], self.position[2], 1.0),
                ..Default::default()
            }
        } else {
            Instance {
                scale: 0.0,
                ..Default::default()
            }
        }
    }
}


pub(crate) struct BallsSystem {
    pub(crate) balls: BufferVec<Ball, Ball>,
    ball_models: Vec<ObjectInstanceId>,
}

impl BallsSystem {
    pub fn new(ctx: &mut WindowContext, renderer: &mut RenderSystem) -> Self {
        let balls = vec![Ball::default(); 50];
        let balls = BufferVec::new(ctx, balls, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);

        let model = renderer.load_model(ctx, "cube.obj", env!("OUT_DIR"));

        let mut ball_models = vec![];
        for _ in 0..balls.len() {
            ball_models.push(renderer.objects.add_instance(ctx, model, Instance::default()));
        }

        BallsSystem {
            balls,
            ball_models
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
                self.balls.set(ctx, 0, new_ball);
            }
            if keycode == &VirtualKeyCode::N {
                new_ball.radius *= -1.0;
                self.balls.set(ctx, 0, new_ball);
            }
        }

        false
    }

    pub fn update(&mut self, ctx: &mut WindowContext, renderer: &mut RenderSystem) {
        for i in 0..self.balls.len() {
            let id = self.ball_models[i];
            self.balls.modify(ctx, i, |ball| {
                if ball.is_active == 0 {
                    return;
                }

                let mut pos = Point4::from(ball.position);
                let mut velocity = Vector4::from(ball.velocity);

                let gravity = -0.001;
                velocity.y += gravity;
                pos += velocity;

                if pos.y < -50.0 {
                    ball.is_active = 0;
                }

                ball.position = pos.into();
                ball.velocity = velocity.into();

                renderer.objects.update_instance(id, |b| {
                    *b = ball.as_instance();
                })
            });
        }
    }
}
