use std::io::{BufReader, Cursor};
use std::ops::Range;
use wgpu::{BindGroup, BindGroupLayout, Buffer, VertexAttribute};

use crate::pipeline::BufferSendRaw;
use crate::render::FrameRenderContext;
use crate::resources::load_string;
use crate::texture;
use crate::texture::Texture;
use crate::window::WindowContext;

pub trait Vertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a>;
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct ModelVertex {
    pub position: [f32; 4],  // 4th is ignored (not even used as w in shader!)
    pub normal: [f32; 4],    // ^ im just afraid of 3s messing with alignment
    pub tex_coords: [f32; 2],
}

pub struct Model {
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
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
    pub material: usize,
}

pub struct ModelInstanceGroup {
    pub model: Model,
    pub instance_count: usize,  // just the amount to render. not the total size of buffer if managed by an ObjectInstances
    pub instance_buffer: Buffer
}

impl<'frame> FrameRenderContext<'frame> {
    pub fn draw_models(&mut self, models: &'frame ModelInstanceGroup) {
        self.render_pass.set_vertex_buffer(1, models.instance_buffer.slice(..));
        self.draw_model(&models.model, models.instance_count);
    }

    pub fn draw_model_once(&mut self, model: &'frame Model) {
        self.draw_model(model, 1);
    }

    pub fn draw_model(&mut self, model: &'frame Model, instance_count: usize){
        for mesh in &model.meshes {
            let material = &model.materials[mesh.material];
            self.draw_mesh(mesh, material, 0..instance_count as _);
        }
    }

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
    pub fn load_model(&mut self, obj_file_name: &str, dir: &str, layout: &BindGroupLayout) -> Model {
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
                let mat_text = load_string(p.file_name().unwrap().to_os_string().into_string().unwrap().as_str(), dir);
                tobj::load_mtl_buf(&mut BufReader::new(Cursor::new(mat_text)))
            },
        ).unwrap();

        let mut materials = Vec::new();
        for m in obj_materials.unwrap() {
            let diffuse_texture = texture::Texture::from_file(&self.device, &self.queue, &m.diffuse_texture, dir);

            // this puts the actual data we care about in the right shape to give the shader
            let bind_group = self.bind_group_texture(layout, &diffuse_texture);

            materials.push(Material {
                name: m.name,
                diffuse_texture,
                bind_group,
            })
        }

        let meshes = models
            .into_iter()
            .map(|m| {
                let vertices = (0..m.mesh.positions.len() / 3)
                    .map(|i| ModelVertex {
                        position: [
                            m.mesh.positions[i * 3],
                            m.mesh.positions[i * 3 + 1],
                            m.mesh.positions[i * 3 + 2],
                            0.0
                        ],
                        tex_coords: if i < m.mesh.texcoords.len() { [m.mesh.texcoords[i * 2], m.mesh.texcoords[i * 2 + 1]] } else { [0.0, 0.0] },
                        normal: [
                            m.mesh.normals[i * 3],
                            m.mesh.normals[i * 3 + 1],
                            m.mesh.normals[i * 3 + 2],
                            0.0
                        ],
                    })
                    .collect::<Vec<_>>();

                let vertex_buffer = self.buffer_init(
                    obj_file_name, &vertices, wgpu::BufferUsages::VERTEX
                );
                let index_buffer = self.buffer_init(
                    obj_file_name, &m.mesh.indices, wgpu::BufferUsages::INDEX
                );

                Mesh {
                    name: obj_file_name.to_string(),
                    vertex_buffer,
                    index_buffer,
                    num_elements: m.mesh.indices.len() as u32,
                    material: m.mesh.material_id.unwrap_or(0),
                }
            })
            .collect::<Vec<_>>();

        Model { meshes, materials }
    }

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
