use wgpu::{BindGroup, BindGroupLayout, Buffer, CommandBuffer, ComputePipeline, RenderPass, RenderPipeline, SurfaceError};
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, WindowEvent};
use crate::model::{Model, ModelVertex};
use crate::pipeline::BufferSendRaw;
use crate::render::{FrameRenderContext, RenderSystem};
use crate::systems::balls::BallsSystem;
use crate::window::{App, WindowContext};

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct Boid {
    position: [f32; 4],
    velocity: [f32; 4]
}

impl BufferSendRaw for Boid {
    const ATTRIBS: Option<&'static [wgpu::VertexAttribute]> = Some(&wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4]);
}

pub(crate) struct BoidsSystem {
    boid_model: Model,
    boids_bind_group_layout: BindGroupLayout,
    boids_buffers: [Buffer; 3],
    boids_render_pipeline: RenderPipeline,
    boids_bind_group: BindGroup,
    boids_compute_pipeline: ComputePipeline,
    boids_count: usize,
}

impl BoidsSystem {
    pub(crate) fn new(ctx: &mut WindowContext, renderer: &RenderSystem, balls: &BallsSystem) -> Self {
        let boid_model = ctx.load_model("teapot.obj", &renderer.texture_bind_group_layout);

        let boids_bind_group_layout = ctx.bind_group_layout_buffer("boids", &[
            (wgpu::ShaderStages::COMPUTE, wgpu::BufferBindingType::Storage { read_only: true }),
            (wgpu::ShaderStages::COMPUTE, wgpu::BufferBindingType::Storage { read_only: false }),
            (wgpu::ShaderStages::COMPUTE, wgpu::BufferBindingType::Storage { read_only: true })
        ]);

        let boids_count = 64 * 3;
        let mut boids = Vec::with_capacity(boids_count);

        for i in 0..boids_count {
            boids.push(Boid {
                position: [(i % 50) as f32, (i % 10) as f32 + 5.0, if i % 2 == 0 { 5.0 } else { -5.0 }, 1.0],
                velocity: [0.0, 0.0, if i % 2 == 0 { (i % 20) as f32 / -100.0} else { (i % 20) as f32 / 100.0}, 0.0],
            })
        }

        let boids_buffers = [
            ctx.buffer_init(
                "boids one", &boids,
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST
            ),
            ctx.buffer_init(
                "boids two", &boids,
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::VERTEX,
            ),
            ctx.buffer_init(
                "boids three", &boids,
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ),
        ];

        let boids_render_pipeline = ctx.render_pipeline(
            "boids", &renderer.render_pipeline_layout, &[ModelVertex::desc_vert(), Boid::desc_inst()], include_str!("../shaders/render_boids.wgsl")
        );

        let boids_bind_group = ctx.bind_group("boids", &boids_bind_group_layout, &[
            boids_buffers[0].as_entire_binding(),
            boids_buffers[1].as_entire_binding(),
            balls.balls_buffer.as_entire_binding()
        ]);

        let boids_compute_pipeline = ctx.compute_pipeline(
            "Boids",
            &ctx.pipeline_layout(&[&boids_bind_group_layout]),
            include_str!("../shaders/boids.wgsl")
        );

        BoidsSystem {
            boid_model,
            boids_bind_group_layout,
            boids_buffers,
            boids_render_pipeline,
            boids_bind_group,
            boids_compute_pipeline,
            boids_count
        }
    }

    pub(crate) fn update(&mut self, ctx: &WindowContext) -> CommandBuffer {
        let mut encoder = ctx.command_encoder("boids update");

        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Boids compute pass"),
            });

            // update the simulation.
            compute_pass.set_pipeline(&self.boids_compute_pipeline);
            compute_pass.set_bind_group(0, &self.boids_bind_group, &[]);
            assert_eq!(self.boids_count % 64, 0);
            compute_pass.dispatch_workgroups((self.boids_count as u32 / 64), 1, 1);
        }

        // shader always reads from 0 and writes to 1. copy 1 to 0 to prep for a new frame.
        encoder.copy_buffer_to_buffer(&self.boids_buffers[1], 0, &self.boids_buffers[0], 0, self.boids_buffers[0].size());

        encoder.finish()
    }

    pub(crate) fn render<'f>(&'f mut self, frame: &mut FrameRenderContext<'f>) {
        frame.render_pass.set_pipeline(&self.boids_render_pipeline);
        frame.render_pass.set_vertex_buffer(1, self.boids_buffers[1].slice(..));
        frame.draw_model(&self.boid_model, self.boids_count);
    }
}
