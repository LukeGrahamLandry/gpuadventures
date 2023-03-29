use std::ops::Range;

use wgpu::{BindGroup, BindGroupLayout, Buffer, BufferSlice, VertexAttribute};

use crate::collections::BufferSendRaw;
use crate::render::FrameRenderContext;
use crate::resources::{MaterialId, ModelId};
use crate::texture::Texture;
use crate::window::WindowContext;

pub trait Vertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a>;
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct ModelVertex {
    pub position: [f32; 4],  // 4th is ignored (not even used as w in shader!)
    pub normal: [f32; 4],    // ^ im just afraid of 3s messing with alignment
    pub tex_coords: [f32; 2],
}

pub struct Model {
    pub meshes: Vec<Mesh>
}

pub struct Material {
    pub name: String,
    pub diffuse_texture: Texture,
    pub bind_group: BindGroup,
}

pub struct Mesh {
    pub name: String,
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub num_elements: u32,
    pub material: MaterialId,
}

pub struct ModelInstanceGroup {
    pub model: Model,
    pub instance_count: usize,  // just the amount to render. not the total size of buffer if managed by an ObjectInstances
    pub instance_buffer: Buffer
}

impl<'frame> FrameRenderContext<'frame> {
    pub fn draw_instanced(&mut self, model_id: ModelId, instance_buffer: BufferSlice<'frame>, instance_count: usize) {
        self.render_pass.set_vertex_buffer(1, instance_buffer);
        let model = self.renderer.models.get_model(model_id);
        self.draw_model(model, instance_count);
    }

    /// You need to set_vertex_buffer(instance_buffer) before calling this
    pub fn draw_model(&mut self, model: &'frame Model, instance_count: usize){
        for mesh in &model.meshes {
            let material = self.renderer.models.get_material(mesh.material);
            self.draw_mesh(mesh, material, 0..instance_count as _);
        }
    }

    /// You need to set_vertex_buffer(instance_buffer) before calling this
    pub fn draw_mesh(&mut self, mesh: &'frame Mesh, material: &'frame Material, instances: Range<u32>){
        self.render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
        self.render_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        self.render_pass.set_bind_group(0, &material.bind_group, &[]);
        self.render_pass.set_bind_group(1, &self.renderer.camera.camera_bind_group, &[]);
        self.render_pass.set_bind_group(2, &self.renderer.lights_bind_group, &[]);
        self.render_pass.draw_indexed(0..mesh.num_elements, 0, instances);
    }
}

impl WindowContext {
    pub fn bind_group_texture(&self, layout: &BindGroupLayout, texture: &Texture) -> BindGroup {
        self.bind_group("texture", layout, &[
            wgpu::BindingResource::TextureView(&texture.view),
            wgpu::BindingResource::Sampler(&texture.sampler)
        ])
    }
}

impl BufferSendRaw for ModelVertex {
    const ATTRIBS: Option<&'static [VertexAttribute]> = Some(&wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x2]);
}

impl BufferSendRaw for u32 {
    const ATTRIBS: Option<&'static [VertexAttribute]> = Some(&wgpu::vertex_attr_array![0 => Uint32]);
}
