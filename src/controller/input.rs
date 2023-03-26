use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, ElementState, KeyboardInput, MouseButton, WindowEvent};
use crate::controller::*;
use crate::pipeline::AsBufferSend;
use crate::window::WindowContext;

impl dyn CameraController {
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
                self.process_keyboard(*key, *state);
            },
            WindowEvent::MouseWheel { delta, .. } => {
                self.process_scroll(delta);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                self.set_mouse_pressed(*state == ElementState::Pressed);
            }
            _ => {},
        };
        false
    }

    pub fn handle_device_event(&mut self, ctx: &mut WindowContext, event: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.process_mouse(delta.0, delta.1);
        }
    }

    pub fn update(&mut self, ctx: &mut WindowContext, camera: &mut CameraHandle) {
        self.update_camera(&mut camera.camera);
        ctx.write_buffer(&camera.camera_buffer, &camera.camera.as_raw());
    }

    pub fn resize(&mut self, camera: &mut CameraHandle, new_size: &PhysicalSize<u32>) {
        camera.camera.resize(new_size.width, new_size.height);
    }
}
