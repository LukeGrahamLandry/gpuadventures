use std::ops::Mul;
use nalgebra::{Matrix4, Perspective3, Point3, Scale3, Transform3, UnitQuaternion, Vector3};
use wgpu::{SurfaceError, VertexAttribute};
use winit::event::{ElementState, KeyboardInput, VirtualKeyCode, WindowEvent};
use crate::pipeline::{AsBufferSend, BufferSendRaw};
use crate::window::{App, WindowContext};

pub struct RawCamera {
    view_proj: [[f32; 4]; 4],
    view_pos: [f32; 4]
}

impl BufferSendRaw for RawCamera {
    const ATTRIBS: &'static [VertexAttribute] =  &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
}


pub struct FullCamera {
    pub camera: Camera,
    pub projection: Projection,
    pub camera_controller: CameraController,
    pub mouse_pressed: bool,
    pub last_update: Instant,
    camera_buffer: wgpu::Buffer,
    pub(crate) camera_bind_group: wgpu::BindGroup,
    pub camera_bind_group_layout: wgpu::BindGroupLayout,
}

impl FullCamera {
    pub fn new(ctx: &mut WindowContext) -> FullCamera {
        let camera_bind_group_layout = ctx.bind_group_layout_buffer("camera", &[
            (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform)
        ]);

        let camera = Camera::new(Point3::new(0.0, 5.0, 10.0), -90.0_f32.to_radians(), -20.0_f32.to_radians());
        let projection= Projection::new(ctx.config.width, ctx.config.height, 45.0_f32.to_radians(), 0.1, 100.0);
        let initial_buffer_data = RawCamera {
            view_pos: camera.position.to_homogeneous().into(),
            view_proj: (projection.calc_matrix() * camera.calc_matrix()).into()
        };

        let camera_buffer = ctx.buffer_init(
            "Camera", &initial_buffer_data,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST
        );

        let camera_bind_group = ctx.bind_group("camera", &camera_bind_group_layout, &[
            camera_buffer.as_entire_binding()
        ]);

        FullCamera {
            camera,
            projection,
            camera_controller: CameraController::new(15.0, 0.4),
            mouse_pressed: false,
            last_update: Instant::now(),
            camera_buffer,
            camera_bind_group,
            camera_bind_group_layout
        }
    }

    pub fn handle_window_event(&mut self, ctx: &mut WindowContext, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput {
                input:
                KeyboardInput {
                    virtual_keycode: Some(key),
                    state,
                    ..
                },
                ..
            } => {
                self.camera_controller.process_keyboard(*key, *state);
            },
            WindowEvent::MouseWheel { delta, .. } => {
                self.camera_controller.process_scroll(delta);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                self.mouse_pressed = *state == ElementState::Pressed;
            }
            _ => {},
        };
        false
    }

    pub fn handle_device_event(&mut self, ctx: &mut WindowContext, event: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            // if self.mouse_pressed {
                self.camera_controller.process_mouse(delta.0, delta.1)
            // }
        }
    }

    pub fn update(&mut self, ctx: &mut WindowContext) {
        self.camera_controller.update_camera(&mut self.camera, &mut self.projection, Instant::now() - self.last_update);
        self.last_update = Instant::now();
        ctx.write_buffer(&self.camera_buffer, &self.as_raw());
    }

    pub fn resize(&mut self, ctx: &mut WindowContext, new_size: &PhysicalSize<u32>) {
        self.projection.resize(new_size.width, new_size.height);
    }
}

impl AsBufferSend<RawCamera> for FullCamera {
    fn as_raw(&self) -> RawCamera {
        RawCamera {
            view_pos: self.camera.position.to_homogeneous().into(),
            view_proj: (self.projection.calc_matrix() * self.camera.calc_matrix()).into()
        }
    }
}


// Stolen from the internet :) //

use std::f32::consts::FRAC_PI_2;
use std::time::{Duration, Instant};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::*;

#[rustfmt::skip]
pub const OPENGL_TO_WGPU_MATRIX: Matrix4<f32> = Matrix4::new(
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 0.5, 0.0,
    0.0, 0.0, 0.5, 1.0,
);

const SAFE_FRAC_PI_2: f32 = FRAC_PI_2 - 0.0001;

#[derive(Debug)]
pub struct Camera {
    pub position: Point3<f32>,
    yaw: f32,
    pitch: f32,
}


impl Camera {
    pub fn new(position: Point3<f32>, yaw: f32, pitch: f32) -> Self {
        Self {
            position,
            yaw,
            pitch,
        }
    }

    pub fn calc_matrix(&self) -> Matrix4<f32> {
        Matrix4::look_at_rh(
            &self.position,
            &(self.position + self.facing()),
            &Vector3::new(0.0, 1.0, 0.0),
        )
    }

    pub fn facing(&self) -> Vector3<f32> {
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        Vector3::new(cos_pitch * cos_yaw, sin_pitch, cos_pitch * sin_yaw)
    }
}

pub struct Projection {
    aspect: f32,
    fovy: f32,
    znear: f32,
    zfar: f32,
    pub scale: f32
}

impl Projection {
    pub fn new(width: u32, height: u32, fovy: f32, znear: f32, zfar: f32) -> Self {
        Self {
            aspect: width as f32 / height as f32,
            fovy,
            znear,
            zfar,
            scale: 1.0
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.aspect = width as f32 / height as f32;
    }

    pub fn calc_matrix(&self) -> Matrix4<f32> {
        OPENGL_TO_WGPU_MATRIX * Scale3::new(self.scale, self.scale, self.scale).to_homogeneous() * Perspective3::new(self.fovy, self.aspect, self.znear, self.zfar).to_homogeneous()
    }
}

#[derive(Debug)]
pub struct CameraController {
    amount_left: f32,
    amount_right: f32,
    amount_forward: f32,
    amount_backward: f32,
    amount_up: f32,
    amount_down: f32,
    rotate_horizontal: f32,
    rotate_vertical: f32,
    scroll: f32,
    speed: f32,
    sensitivity: f32,
    control_held: bool
}

impl CameraController {
    pub fn new(speed: f32, sensitivity: f32) -> Self {
        Self {
            amount_left: 0.0,
            amount_right: 0.0,
            amount_forward: 0.0,
            amount_backward: 0.0,
            amount_up: 0.0,
            amount_down: 0.0,
            rotate_horizontal: 0.0,
            rotate_vertical: 0.0,
            scroll: 0.0,
            speed,
            sensitivity,
            control_held: false
        }
    }

    pub fn process_keyboard(&mut self, key: VirtualKeyCode, state: ElementState) -> bool {
        let amount = if state == ElementState::Pressed {
            1.0
        } else {
            0.0
        };
        match key {
            VirtualKeyCode::W | VirtualKeyCode::Up => {
                self.amount_forward = amount;
                true
            }
            VirtualKeyCode::S | VirtualKeyCode::Down => {
                self.amount_backward = amount;
                true
            }
            VirtualKeyCode::A | VirtualKeyCode::Left => {
                self.amount_left = amount;
                true
            }
            VirtualKeyCode::D | VirtualKeyCode::Right => {
                self.amount_right = amount;
                true
            }
            VirtualKeyCode::Space => {
                self.amount_up = amount;
                true
            }
            VirtualKeyCode::LShift => {
                self.amount_down = amount;
                true
            },
            VirtualKeyCode::LControl => {
                self.control_held = state == ElementState::Pressed;
                true
            }
            _ => false,
        }
    }

    pub fn process_mouse(&mut self, mouse_dx: f64, mouse_dy: f64) {
        self.rotate_horizontal = mouse_dx as f32;
        self.rotate_vertical = mouse_dy as f32;
    }

    pub fn process_scroll(&mut self, delta: &MouseScrollDelta) {
        self.scroll = match delta {
            // I'm assuming a line is about 100 pixels
            MouseScrollDelta::LineDelta(_, scroll) => -scroll * 0.5,
            MouseScrollDelta::PixelDelta(PhysicalPosition { y: scroll, .. }) => -*scroll as f32,
        };
    }

    pub fn update_camera(&mut self, camera: &mut Camera, projection: &mut Projection, dt: Duration) {
        let dt = dt.as_secs_f32();
        let move_speed = self.speed * if self.control_held { 5.0 } else { 1.0 };

        // Move forward/backward and left/right
        let (yaw_sin, yaw_cos) = camera.yaw.sin_cos();
        let forward = Vector3::new(yaw_cos, 0.0, yaw_sin).normalize();
        let right = Vector3::new(-yaw_sin, 0.0, yaw_cos).normalize();
        camera.position += forward * (self.amount_forward - self.amount_backward) * move_speed * dt;
        camera.position += right * (self.amount_right - self.amount_left) * move_speed * dt;

        projection.scale += self.scroll / 5.0 * projection.scale * dt;
        projection.scale = projection.scale.clamp(0.5, 50.0);
        self.scroll = 0.0;

        // Move up/down. Since we don't use roll, we can just
        // modify the y coordinate directly.
        camera.position.y += (self.amount_up - self.amount_down) * move_speed * dt;

        // Rotate
        camera.yaw += self.rotate_horizontal * self.sensitivity * dt;
        camera.pitch += -self.rotate_vertical * self.sensitivity * dt;

        // If process_mouse isn't called every frame, these values
        // will not get set to zero, and the camera will rotate
        // when moving in a non cardinal direction.
        self.rotate_horizontal = 0.0;
        self.rotate_vertical = 0.0;

        camera.pitch = camera.pitch.clamp(-SAFE_FRAC_PI_2, SAFE_FRAC_PI_2);
    }
}
