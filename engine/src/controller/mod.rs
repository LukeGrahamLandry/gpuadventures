use nalgebra::Point3;
use winit::event::{ElementState, MouseScrollDelta, VirtualKeyCode};

pub mod camera;
pub mod spectator;
pub mod input;

/// A CameraPerspective synced to the GPU to be used by a RenderSystem.
pub struct CameraHandle {
    pub camera: CameraPerspective,
    pub camera_buffer: wgpu::Buffer,
    pub camera_bind_group: wgpu::BindGroup,
    pub camera_bind_group_layout: wgpu::BindGroupLayout,
}

/// A strategy for moving a CameraPerspective based on user input.
pub trait CameraController {
    fn process_scroll(&mut self, delta: &MouseScrollDelta);
    fn process_mouse(&mut self, mouse_dx: f64, mouse_dy: f64);
    fn process_keyboard(&mut self, key: VirtualKeyCode, state: ElementState) -> bool;
    fn set_mouse_pressed(&mut self, pressed: bool);

    /// Adjusts the CameraPerspective based on any user input received this frame.
    fn update_camera(&mut self, camera: &mut CameraPerspective);
}

/// A projection that can be used when rendering the world.
#[derive(Debug)]
pub struct CameraPerspective {
    pub pos: Point3<f32>,
    pub yaw: f32,
    pub pitch: f32,
    pub aspect: f32,
    pub fovy: f32,
    pub znear: f32,
    pub zfar: f32,
    pub scale: f32
}

/// Raw form of a CameraPerspective to be sent to the GPU.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct RawCamera {
    view_proj: [[f32; 4]; 4],
    view_pos: [f32; 4]
}
