use std::io::{BufReader, Cursor};
use std::ops::Range;

use wgpu::{BindGroup, BindGroupLayout, Buffer, BufferSlice, VertexAttribute};

use crate::collections::BufferSendRaw;
use crate::render::FrameRenderContext;
use crate::resources::{load_string, MaterialId, ModelId, ResourceLoader};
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

impl Model {
    pub(crate) fn from_file(loader: &mut ResourceLoader, ctx: &mut WindowContext, obj_file_name: &str, dir: &str) -> Model {
        let obj_text = load_string(obj_file_name, dir);
        let obj_cursor = Cursor::new(obj_text);
        let mut obj_reader = BufReader::new(obj_cursor);

        let (models, obj_materials) = tobj::load_obj_buf(
            &mut obj_reader,
            &tobj::LoadOptions {
                triangulate: true,
                single_index: true,
                ..Default::default()
            },
            |p| {
                // TODO: mtl files still loaded multiple times when used from multiple objs
                let mat_text = load_string(p.to_str().unwrap(), dir);
                tobj::load_mtl_buf(&mut BufReader::new(Cursor::new(mat_text)))
            },
        ).unwrap();

        let mut meshes = vec![];

        for m in models {
            let vertex_count = m.mesh.positions.len() / 3;
            let mut vertices = Vec::with_capacity(vertex_count);
            for i in 0..vertex_count {
                let normal = [
                    m.mesh.normals[i * 3],
                    m.mesh.normals[i * 3 + 1],
                    m.mesh.normals[i * 3 + 2],
                    0.0
                ];

                let position = [
                    m.mesh.positions[i * 3],
                    m.mesh.positions[i * 3 + 1],
                    m.mesh.positions[i * 3 + 2],
                    0.0
                ];

                let tex_coords = if i < m.mesh.texcoords.len() {
                    [m.mesh.texcoords[i * 2], m.mesh.texcoords[i * 2 + 1]]
                } else {
                    [0.0, 0.0]
                };

                vertices.push(ModelVertex { position, normal, tex_coords });
            }

            let vertex_buffer = ctx.buffer_init(
                obj_file_name, &vertices, wgpu::BufferUsages::VERTEX
            );
            let index_buffer = ctx.buffer_init(
                obj_file_name, &m.mesh.indices, wgpu::BufferUsages::INDEX
            );

            let material = m.mesh.material_id.unwrap_or(0);
            let material = &obj_materials.as_ref().unwrap()[material];
            let material = loader.load_texture(ctx, &material.diffuse_texture, dir);
            let mesh = Mesh {
                name: obj_file_name.to_string(),
                vertex_buffer,
                index_buffer,
                num_elements: m.mesh.indices.len() as u32,
                material
            };

            meshes.push(mesh);
        }

        Model { meshes }
    }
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
