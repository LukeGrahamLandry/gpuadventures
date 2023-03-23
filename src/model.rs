use std::io::{BufReader, Cursor};
use std::ops::Range;
use wgpu::{BindGroup, RenderPass};
use wgpu::util::DeviceExt;
use crate::resources::load_string;
use crate::state::as_raw_bytes;
use crate::texture;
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
    pub diffuse_texture: texture::Texture,
    pub bind_group: wgpu::BindGroup,
}

pub struct Mesh {
    pub name: String,
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub num_elements: u32,
    pub material: usize,
}

impl<'me: 'frame, 'frame> Mesh {
    pub(crate) fn draw(&'me self, material: &'me Material, render_pass: &mut RenderPass<'frame>, camera_bind_group: &'frame wgpu::BindGroup, lights_bind_group: &'frame BindGroup) {
        self.draw_instanced(material, render_pass, 0..1, camera_bind_group, lights_bind_group);
    }

    pub(crate) fn draw_instanced(&'me self, material: &'me Material, render_pass: &mut RenderPass<'frame>, instances: Range<u32>, camera_bind_group: &'frame wgpu::BindGroup, lights_bind_group: &'frame BindGroup){
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        render_pass.set_bind_group(0, &material.bind_group, &[]);
        render_pass.set_bind_group(1, camera_bind_group, &[]);
        render_pass.set_bind_group(2, lights_bind_group, &[]);
        render_pass.draw_indexed(0..self.num_elements, 0, instances);
    }
}

impl<'me: 'frame, 'frame> Model {
    pub(crate) fn draw(&'me self, render_pass: &mut RenderPass<'frame>, camera_bind_group: &'frame wgpu::BindGroup, lights_bind_group: &'frame BindGroup) {
        self.draw_instanced(render_pass, 0..1, camera_bind_group, lights_bind_group);
    }

    pub(crate) fn draw_instanced(&'me self, render_pass: &mut RenderPass<'frame>, instances: Range<u32>, camera_bind_group: &'frame wgpu::BindGroup, lights_bind_group: &'frame BindGroup){
        for mesh in &self.meshes {
            let material = &self.materials[mesh.material];
            mesh.draw_instanced(material, render_pass, instances.clone(), camera_bind_group, lights_bind_group);
        }
    }
}

impl WindowContext {
    pub fn load_model(&mut self, file_name: &str, layout: &wgpu::BindGroupLayout) -> Model {
        let obj_text = load_string(file_name);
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
                let mat_text = load_string(p.file_name().unwrap().to_os_string().into_string().unwrap().as_str());
                tobj::load_mtl_buf(&mut BufReader::new(Cursor::new(mat_text)))
            },
        ).unwrap();

        let mut materials = Vec::new();
        for m in obj_materials.unwrap() {
            let diffuse_texture = texture::Texture::from_file(&self.device, &self.queue, &m.diffuse_texture);

            // this puts the actual data we care about in the right shape to give the shader
            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&diffuse_texture.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&diffuse_texture.sampler),
                    },
                ],
                label: Some(&*m.name),
            });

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

                let vertex_buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("{:?} Vertex Buffer", file_name)),
                    contents: as_raw_bytes(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let index_buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("{:?} Index Buffer", file_name)),
                    contents: as_raw_bytes(&m.mesh.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });

                Mesh {
                    name: file_name.to_string(),
                    vertex_buffer,
                    index_buffer,
                    num_elements: m.mesh.indices.len() as u32,
                    material: m.mesh.material_id.unwrap_or(0),
                }
            })
            .collect::<Vec<_>>();

        Model { meshes, materials }
    }
}

impl ModelVertex {
    const ATTRIBS: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x2];
}

impl Vertex for ModelVertex {
    fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        use std::mem;

        wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}
