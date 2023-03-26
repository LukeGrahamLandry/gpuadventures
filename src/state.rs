use std::fmt::Debug;
use std::mem::{size_of, transmute};
use nalgebra::{Matrix, Matrix4, Matrix4x5, Point3, Point4, Quaternion, Rotation3, Transform3, Unit, UnitQuaternion, Vector2, Vector3, Vector4};
use wgpu::{CommandEncoder, MapMode, RenderPass, VertexBufferLayout};
use wgpu::util::DeviceExt;
use winit::event::{DeviceEvent, ElementState, KeyboardInput, VirtualKeyCode, WindowEvent};
use crate::model::{Material, Model, ModelVertex, Vertex};
use crate::{resources, texture};
use crate::pipeline::{AsBufferSend, BufferSendRaw};
use crate::window::{App, WindowContext};
use noise::{NoiseFn, Perlin, Seedable, Simplex};
use crate::systems::camera::FullCamera;
use crate::systems::boids::BoidsSystem;
use crate::systems::balls::BallsSystem;
use crate::systems::terrain::{Chunk, TerrainSystem};
use crate::render::{FrameRenderContext, RenderSystem};
use crate::systems::cubes::CubesSystem;
use crate::systems::lights::LightsSystem;

pub(crate) struct State {
    renderer: RenderSystem,
    boids: BoidsSystem,
    balls: BallsSystem,
    cubes: CubesSystem,
    terrain: TerrainSystem,
    lights: LightsSystem,
}

impl App for State {
    fn new(ctx: &mut WindowContext) -> Self {
        let camera = FullCamera::new(ctx);
        let renderer = RenderSystem::new(ctx, camera);
        let balls = BallsSystem::new(ctx, &renderer);
        let boids = BoidsSystem::new(ctx, &renderer, &balls);
        let cubes = CubesSystem::new(ctx, &renderer);
        let terrain = TerrainSystem::new(ctx, &renderer);
        let lights = LightsSystem::new(ctx, &renderer);

        State {
            renderer,
            boids,
            balls,
            cubes,
            terrain,
            lights
        }
    }

    fn handle_window_event(&mut self, ctx: &mut WindowContext, event: &WindowEvent) -> bool {
        self.renderer.handle_window_event(ctx, event);
        self.balls.handle_window_event(ctx, &self.renderer.camera, event);
        false
    }

    fn handle_device_event(&mut self, ctx: &mut WindowContext, event: &DeviceEvent) {
        self.renderer.handle_device_event(ctx, event);
    }

    fn update(&mut self, ctx: &mut WindowContext) {
        self.renderer.update(ctx);
        self.balls.update(ctx);
        self.lights.update(ctx, &mut self.renderer);
        self.cubes.update(ctx);
    }

    fn render(&mut self, ctx: &mut WindowContext) -> Result<(), wgpu::SurfaceError> {
        let mut encoder = ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        });

        {
            self.boids.update(&mut encoder);
        }

        let output = ctx.surface.get_current_texture()?;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        {
            let render_pass = ctx.render_pass(&mut encoder, &view, &self.renderer.depth_texture.view);

            let mut frame = FrameRenderContext {
                ctx,
                renderer: &self.renderer,
                render_pass
            };

            self.lights.render(&mut frame);
            self.terrain.render(&mut frame);
            self.cubes.render(&mut frame);
            self.boids.render(&mut frame);
            self.balls.render(&mut frame);
        }

        ctx.queue.submit(std::iter::once(encoder.finish()));

        output.present();

        Ok(())
    }

    fn resize(&mut self, ctx: &mut WindowContext, new_size: winit::dpi::PhysicalSize<u32>) {
        self.renderer.resize(ctx, &new_size);
    }
}
