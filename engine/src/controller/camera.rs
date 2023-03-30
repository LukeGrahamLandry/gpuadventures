use std::f32::consts::FRAC_PI_2;
use nalgebra::{Matrix4, Perspective3, Point3, Scale3, Vector3};
use wgpu::VertexAttribute;
use crate::collections::{AsBufferSend, BufferSendRaw};
use crate::controller::*;
use crate::window::WindowContext;

impl CameraHandle {
    pub fn new(ctx: &WindowContext) -> CameraHandle {
        let camera_bind_group_layout = ctx.bind_group_layout_buffer("Camera", &[
            (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform)
        ]);

        let mut camera = CameraPerspective::new();
        camera.resize(ctx.size.borrow().width, ctx.size.borrow().height);

        let camera_buffer = ctx.buffer_init(
            "Camera", &camera.as_raw(),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST
        );

        let camera_bind_group = ctx.bind_group("camera", &camera_bind_group_layout, &[
            camera_buffer.as_entire_binding()
        ]);

        CameraHandle {
            camera,
            camera_buffer,
            camera_bind_group,
            camera_bind_group_layout,
        }
    }
}

impl AsBufferSend<RawCamera> for CameraPerspective {
    fn as_raw(&self) -> RawCamera {
        RawCamera {
            view_pos: self.pos.to_homogeneous().into(),
            view_proj: self.calc_matrix().into()
        }
    }
}

impl BufferSendRaw for RawCamera {
    const ATTRIBS: Option<&'static [VertexAttribute]> = Some(&wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4]);
}

impl CameraPerspective {
    pub fn new() -> CameraPerspective {
        CameraPerspective {
            pos: Point3::new(0.0, 5.0, 10.0),
            yaw: -90.0_f32.to_radians(),
            pitch: -20.0_f32.to_radians(),
            aspect: 1.0,  // set by resize()
            fovy: 45.0_f32.to_radians(),
            znear: 0.1,
            zfar: 100.0,
            scale: 1.0,
        }
    }

    pub fn calc_matrix(&self) -> Matrix4<f32> {
        let player = Matrix4::look_at_rh(
            &self.pos,
            &(self.pos + self.facing()),
            &Vector3::new(0.0, 1.0, 0.0),
        );

        let projection = OPENGL_TO_WGPU_MATRIX * Scale3::new(self.scale, self.scale, self.scale).to_homogeneous() * Perspective3::new(self.fovy, self.aspect, self.znear, self.zfar).to_homogeneous();

        projection * player
    }

    pub fn facing(&self) -> Vector3<f32> {
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        Vector3::new(cos_pitch * cos_yaw, sin_pitch, cos_pitch * sin_yaw)
    }

    pub fn position(&self) -> Point3<f32> {
        self.pos
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.aspect = width as f32 / height as f32;
    }
}

#[rustfmt::skip]
pub const OPENGL_TO_WGPU_MATRIX: Matrix4<f32> = Matrix4::new(
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 0.5, 0.0,
    0.0, 0.0, 0.5, 1.0,
);

pub const SAFE_FRAC_PI_2: f32 = FRAC_PI_2 - 0.0001;
