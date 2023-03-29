use winit::event::{DeviceEvent, WindowEvent};

use engine::controller::CameraController;
use engine::controller::spectator::SpectatorCameraController;
use engine::render::{FrameRenderContext, RenderSystem};
use engine::window::{App, WindowContext};

use crate::systems::balls::BallsSystem;
use crate::systems::boids::BoidsSystem;
use crate::systems::cubes::CubesSystem;
use crate::systems::lights::LightsSystem;
use crate::systems::terrain::TerrainSystem;

mod systems;

pub(crate) struct State {
    renderer: RenderSystem,
    boids: BoidsSystem,
    balls: BallsSystem,
    cubes: CubesSystem,
    terrain: TerrainSystem,
    lights: LightsSystem,
    player_controller: Box<dyn CameraController>
}

impl App for State {
    fn new(ctx: &mut WindowContext) -> Self {
        let mut renderer = RenderSystem::new(ctx);
        let player_controller = SpectatorCameraController::new(15.0, 0.4);
        let balls = BallsSystem::new(ctx, &renderer);
        let boids = BoidsSystem::new(ctx, &renderer, &balls);
        let cubes = CubesSystem::new(ctx, &mut renderer);
        let terrain = TerrainSystem::new(ctx, &renderer);
        let lights = LightsSystem::new(ctx, &renderer);

        engine::run_tests(ctx);

        State {
            renderer,
            player_controller: Box::new(player_controller),
            boids,
            balls,
            cubes,
            terrain,
            lights
        }
    }

    fn handle_window_event(&mut self, ctx: &mut WindowContext, event: &WindowEvent) -> bool {
        self.balls.handle_window_event(ctx, &self.renderer.camera.camera, event);
        self.player_controller.handle_window_event(event);

        false
    }

    fn handle_device_event(&mut self, _ctx: &mut WindowContext, event: &DeviceEvent) {
        self.player_controller.handle_device_event(event);
    }

    fn update(&mut self, ctx: &mut WindowContext) {
        self.player_controller.update(ctx, &mut self.renderer.camera);
        self.balls.update(ctx);
        self.lights.update(ctx, &mut self.renderer);
        self.cubes.update(&mut self.renderer);
        self.renderer.update(ctx);
    }

    fn render(&mut self, ctx: &mut WindowContext) -> Result<(), wgpu::SurfaceError> {
        let mut encoder = ctx.command_encoder("render");

        let output = ctx.surface.get_current_texture()?;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        {
            let render_pass = ctx.render_pass(&mut encoder, &view, &self.renderer.depth_texture.view);

            let mut frame = FrameRenderContext {
                ctx,
                renderer: &self.renderer,
                render_pass
            };

            self.renderer.render(&mut frame);
            self.lights.render(&mut frame);
            self.terrain.render(&mut frame);
            self.boids.render(&mut frame);
            self.balls.render(&mut frame);
        };

        ctx.queue.submit([
            self.boids.update(ctx),
            encoder.finish()
        ].into_iter());

        output.present();

        Ok(())
    }

    fn resize(&mut self, ctx: &mut WindowContext, new_size: winit::dpi::PhysicalSize<u32>) {
        self.renderer.resize(ctx, &new_size);
    }
}

fn main() {
    env_logger::init();
    pollster::block_on(WindowContext::run(State::new));
}
