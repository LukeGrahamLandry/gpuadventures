use std::rc::Rc;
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
    ctx: Rc<WindowContext>,
    renderer: RenderSystem,
    boids: BoidsSystem,
    balls: BallsSystem,
    cubes: CubesSystem,
    terrain: TerrainSystem,
    lights: LightsSystem,
    player_controller: Box<dyn CameraController>
}

impl App for State {
    fn new(ctx: Rc<WindowContext>) -> Self {
        let mut renderer = RenderSystem::new(ctx.clone());
        let player_controller = SpectatorCameraController::new(15.0, 0.4);
        let balls = BallsSystem::new(ctx.clone(), &mut renderer);
        let boids = BoidsSystem::new(ctx.clone(), &mut renderer, &balls);
        let cubes = CubesSystem::new(&mut renderer);
        let terrain = TerrainSystem::new(&ctx, &mut renderer);
        let lights = LightsSystem::new(&ctx, &mut renderer);

        engine::run_tests(ctx.clone());

        State {
            ctx,
            renderer,
            player_controller: Box::new(player_controller),
            boids,
            balls,
            cubes,
            terrain,
            lights
        }
    }

    fn handle_window_event(&mut self, event: &WindowEvent) -> bool {
        self.balls.handle_window_event(&self.renderer.camera.camera, event);
        self.player_controller.handle_window_event(event);

        false
    }

    fn handle_device_event(&mut self, event: &DeviceEvent) {
        self.player_controller.handle_device_event(event);
    }

    fn update(&mut self) {
        self.player_controller.update(&self.ctx, &mut self.renderer.camera);
        self.balls.update(&mut self.renderer);
        self.lights.update(&mut self.renderer);
        self.cubes.update(&mut self.renderer);
        self.renderer.update();
    }

    fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        let mut encoder = self.ctx.command_encoder("render");

        let output = self.ctx.surface.get_current_texture()?;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        {
            let render_pass = self.ctx.render_pass(&mut encoder, &view, &self.renderer.depth_texture.view);

            let mut frame = FrameRenderContext {
                ctx: &self.ctx,
                renderer: &self.renderer,
                render_pass
            };

            self.renderer.render(&mut frame);
            self.lights.render(&mut frame);
            self.terrain.render(&mut frame);
            self.boids.render(&mut frame);
        };

        self.ctx.queue.submit([
            self.boids.update(),
            encoder.finish()
        ].into_iter());

        output.present();

        Ok(())
    }

    fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        self.renderer.resize(&new_size);
    }
}

fn main() {
    env_logger::init();
    pollster::block_on(WindowContext::run(State::new));
}
