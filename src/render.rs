use nalgebra::{Matrix4, Point4, Unit, UnitQuaternion, Vector3, Vector4};
use wgpu::{BindGroup, BindGroupLayout, Buffer, PipelineLayout, RenderPass, RenderPipeline};
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, WindowEvent};
use crate::model::ModelVertex;
use crate::pipeline::{AsBufferSend, BufferSendRaw};
use crate::systems::camera::FullCamera;
use crate::texture;
use crate::texture::Texture;
use crate::window::WindowContext;

pub struct Instance {
    pub position: Vector4<f32>,
    pub rotation: Matrix4<f32>
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct InstanceRaw {
    pub translate: [f32; 4],
    pub rotate: [[f32; 4]; 4],
}

impl BufferSendRaw for InstanceRaw {
    const ATTRIBS: &'static [wgpu::VertexAttribute] =
        &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
}

impl AsBufferSend<InstanceRaw> for Instance {
    fn as_raw(&self) -> InstanceRaw {
        InstanceRaw {
            translate: self.position.into(),
            rotate: self.rotation.into()
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct PointLight {
    pub position: [f32; 4],
    pub colour: [f32; 4]
}

impl BufferSendRaw for PointLight {
    const ATTRIBS: &'static [wgpu::VertexAttribute] =
        &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4];
}

pub struct RenderSystem {
    pub camera: FullCamera,
    pub lights_bind_group_layout: BindGroupLayout,
    pub texture_bind_group_layout: BindGroupLayout,
    pub lights: Vec<PointLight>,
    pub lights_buffer: Buffer,
    pub lights_bind_group: BindGroup,
    pub render_pipeline_layout: PipelineLayout,
    pub depth_texture: Texture,
    pub render_pipeline: RenderPipeline
}

impl RenderSystem {
    pub fn new(ctx: &mut WindowContext, camera: FullCamera) -> Self {
        let texture_bind_group_layout = ctx.bind_group_layout_texture();

        let lights_bind_group_layout = ctx.bind_group_layout_buffer("lights", &[
            (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Storage { read_only: true })
        ]);

        let lights = vec![PointLight { position: [3.0, 2.0, 3.0, 1.0], colour: [1.0, 1.0, 1.0, 0.0] }];

        let lights_buffer = ctx.buffer_init(
            "Lights", &lights,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX
        );

        let lights_bind_group = ctx.bind_group("lights", &lights_bind_group_layout, &[
            lights_buffer.as_entire_binding()
        ]);

        let render_pipeline_layout = ctx.pipeline_layout(&[
            &texture_bind_group_layout,
            &camera.camera_bind_group_layout,
            &lights_bind_group_layout,
        ]);

        let depth_texture = Texture::create_depth_texture(&ctx.device, &ctx.config, "depth_texture");

        let render_pipeline = ctx.render_pipeline(
            "main", &render_pipeline_layout, &[ModelVertex::desc_vert(), InstanceRaw::desc_inst()], include_str!("shaders/shader.wgsl")
        );

        RenderSystem {
            camera,
            lights_bind_group_layout,
            texture_bind_group_layout,
            lights,
            lights_buffer,
            lights_bind_group,
            render_pipeline_layout,
            depth_texture,
            render_pipeline,
        }
    }

    pub fn handle_window_event(&mut self, ctx: &mut WindowContext, event: &WindowEvent) -> bool {
        self.camera.handle_window_event(ctx, event)
    }

    pub fn handle_device_event(&mut self, ctx: &mut WindowContext, event: &DeviceEvent) {
        self.camera.handle_device_event(ctx, event);
    }

    pub fn update(&mut self, ctx: &mut WindowContext) {
        self.camera.update(ctx);
    }

    pub fn resize(&mut self, ctx: &mut WindowContext, new_size: &PhysicalSize<u32>) {
        if ctx.resize(new_size) {
            self.depth_texture = Texture::create_depth_texture(&ctx.device, &ctx.config, "depth_texture");
            self.camera.resize(ctx, new_size);
        }
    }
}

pub struct FrameRenderContext<'frame> {
    pub ctx: &'frame WindowContext,
    pub renderer: &'frame RenderSystem,
    pub render_pass: RenderPass<'frame>
}
