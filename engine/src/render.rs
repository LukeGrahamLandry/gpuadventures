use std::rc::Rc;
use nalgebra::{Matrix4, Vector4};
use wgpu::{BindGroup, BindGroupLayout, PipelineLayout, RenderPass, RenderPipeline};
use winit::dpi::PhysicalSize;

use crate::collections::{AsBufferSend, BufferSendRaw};
use crate::collections::buffer_vec::{BufferVec, BufferUpdateResult};
use crate::controller::CameraHandle;
use crate::model::ModelVertex;
use crate::objects::WorldObjectSystem;
use crate::resources::{ModelId, ResourceLoader};
use crate::texture::Texture;
use crate::window::WindowContext;

#[derive(Clone, Debug)]
pub struct Instance {
    pub position: Vector4<f32>,
    pub rotation: Matrix4<f32>,
    pub scale: f32
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct InstanceRaw {
    pub transform: [[f32; 4]; 4],
}

impl Default for InstanceRaw {
    fn default() -> Self {
        InstanceRaw {
            transform: Matrix4::identity().into()
        }
    }
}

impl Default for Instance {
    fn default() -> Self {
        Instance {
            position: Vector4::new(0.0, 0.0, 0.0, 1.0),
            rotation: Matrix4::identity(),
            scale: 1.0,
        }
    }
}

impl BufferSendRaw for InstanceRaw {
    const ATTRIBS: Option<&'static [wgpu::VertexAttribute]> = Some(
        &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4]);
}

impl AsBufferSend<InstanceRaw> for Instance {
    // TODO: seems cringe to be doing matrix multiplies on the cpu.
    fn as_raw(&self) -> InstanceRaw {
        let transform = Matrix4::new_translation(&self.position.xyz()) * Matrix4::new_scaling(self.scale) * self.rotation;
        InstanceRaw {
            transform: transform.into()
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct PointLight {
    pub position: [f32; 4],
    pub colour: [f32; 4]
}

impl BufferSendRaw for PointLight {
    const ATTRIBS: Option<&'static [wgpu::VertexAttribute]> = Some(
        &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4]);
}

pub struct RenderSystem {
    ctx: Rc<WindowContext>,
    pub camera: CameraHandle,
    pub lights_bind_group_layout: BindGroupLayout,
    pub lights: BufferVec<PointLight, PointLight>,
    pub lights_bind_group: BindGroup,
    pub render_pipeline_layout: PipelineLayout,
    pub depth_texture: Texture,
    pub render_pipeline: RenderPipeline,
    pub objects: WorldObjectSystem,
    pub models: ResourceLoader
}

impl RenderSystem {
    pub fn new(ctx: Rc<WindowContext>) -> Self {
        let texture_bind_group_layout = ctx.bind_group_layout_texture();

        let lights_bind_group_layout = ctx.bind_group_layout_buffer("lights", &[
            (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Storage { read_only: true })
        ]);

        let lights = vec![PointLight { position: [3.0, 2.0, 3.0, 1.0], colour: [1.0, 1.0, 1.0, 0.0] }];
        let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX;
        let lights = BufferVec::new(ctx.clone(), lights, usage);

        let lights_bind_group = ctx.bind_group("lights", &lights_bind_group_layout, &[
            lights.as_entire_binding()
        ]);

        let camera = CameraHandle::new(&ctx);

        let render_pipeline_layout = ctx.pipeline_layout(&[
            &texture_bind_group_layout,
            &camera.camera_bind_group_layout,
            &lights_bind_group_layout,
        ]);

        let depth_texture = Texture::create_depth_texture(&ctx.device, &ctx.config.borrow(), "depth_texture");

        let render_pipeline = ctx.render_pipeline(
            "main", &render_pipeline_layout, &[ModelVertex::desc_vert(), InstanceRaw::desc_inst()], include_str!("shaders/shader.wgsl")
        );

        RenderSystem {
            camera,
            lights_bind_group_layout,
            lights,
            lights_bind_group,
            render_pipeline_layout,
            depth_texture,
            render_pipeline,
            objects: WorldObjectSystem::new(ctx.clone()),
            models: ResourceLoader::new(ctx.clone(), texture_bind_group_layout),
            ctx
        }
    }

    pub fn render<'f>(&'f self, frame: &mut FrameRenderContext<'f>) {
        self.objects.render(frame);
    }

    pub fn update(&mut self) {
        self.objects.update();

        if self.lights.update().resized() {
            self.lights_bind_group = self.ctx.bind_group("lights", &self.lights_bind_group_layout, &[
                self.lights.as_entire_binding()
            ]);
        }
    }

    pub fn resize(&mut self, new_size: &PhysicalSize<u32>) {
        if self.ctx.resize(new_size) {
            self.depth_texture = Texture::create_depth_texture(&self.ctx.device, &self.ctx.config.borrow(), "depth_texture");
            self.camera.camera.resize(new_size.width, new_size.height);
        }
    }

    pub fn load_model(&mut self, obj_file_name: &str, dir: &str) -> ModelId {
        self.models.load_model(obj_file_name, dir)
    }

    pub fn texture_bind_group_layout(&self) -> &BindGroupLayout {
        &self.models.texture_bind_group_layout
    }
}

pub struct FrameRenderContext<'frame> {
    pub ctx: &'frame WindowContext,
    pub renderer: &'frame RenderSystem,
    pub render_pass: RenderPass<'frame>
}
