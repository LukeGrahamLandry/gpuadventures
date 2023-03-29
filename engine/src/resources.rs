use std::collections::HashMap;
use std::io::{BufReader, Cursor};
use wgpu::BindGroupLayout;
use crate::model::{Material, Mesh, Model, ModelVertex};
use crate::texture::Texture;
use crate::window::WindowContext;

#[derive(Eq, PartialEq, Hash, Copy, Clone, Debug)]
pub struct ModelId(u64);

#[derive(Eq, PartialEq, Hash, Copy, Clone, Debug)]
pub struct MaterialId(u64);

enum ResourceId {
    Material(MaterialId),
    Model(ModelId)
}

pub struct ResourceLoader {
    pub(crate) texture_bind_group_layout: BindGroupLayout,
    models: HashMap<ModelId, Model>,
    materials: HashMap<MaterialId, Material>,
    paths: HashMap<String, ResourceId>
}

impl ResourceLoader {
    pub fn new(texture_bind_group_layout: BindGroupLayout) -> ResourceLoader{
        ResourceLoader {
            texture_bind_group_layout,
            models: Default::default(),
            materials: Default::default(),
            paths: Default::default(),
        }
    }

    /// Loads a model from a .obj file.
    /// Results are cached by filename so it's free to load the same model multiple times.
    pub fn load_model(&mut self, ctx: &mut WindowContext, obj_file_name: &str, dir: &str) -> ModelId {
        let key = String::from(obj_file_name) + dir;
        let model = self.paths.get(&key);
        match model {
            None => {
                let model = self.load_model_inner(ctx, obj_file_name, dir);
                let id = ModelId(fastrand::u64(0..u64::MAX));
                self.models.insert(id, model);
                self.paths.insert(key, ResourceId::Model(id));
                id
            }
            Some(model) => {
                match model {
                    ResourceId::Model(id) => { *id },
                    _ => {
                        panic!("{} / {} is not a model file", dir, obj_file_name);
                    }
                }
            }
        }
    }

    /// Loads a texture from an image file.
    /// Results are cached by filename so it's free to load the same texture multiple times.
    pub fn load_texture(&mut self, ctx: &mut WindowContext, file_name: &str, dir: &str) -> MaterialId {
        let key = String::from(file_name) + dir;
        let model = self.paths.get(&key);
        match model {
            None => {
                let diffuse_texture = Texture::from_file(&ctx.device, &ctx.queue, file_name, dir);
                let bind_group = ctx.bind_group_texture(&self.texture_bind_group_layout, &diffuse_texture);

                let material = Material {
                    name: String::from(file_name),
                    diffuse_texture,
                    bind_group
                };

                let id = MaterialId(fastrand::u64(0..u64::MAX));
                self.materials.insert(id, material);
                self.paths.insert(key, ResourceId::Material(id));
                id
            }
            Some(res) => {
                match res {
                    ResourceId::Material(id) => { *id },
                    _ => {
                        panic!("{} / {} is not a texture file", dir, file_name);
                    }
                }
            }
        }
    }

    fn load_model_inner(&mut self, ctx: &mut WindowContext, obj_file_name: &str, dir: &str) -> Model {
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
            let material = self.load_texture(ctx, &material.diffuse_texture, dir);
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

    // safe to unwrap since i never remove models and nobody else can create a ModelId
    pub fn get_model(&self, id: ModelId) -> &Model {
        self.models.get(&id).unwrap()
    }

    pub fn get_material(&self, id: MaterialId) -> &Material {
        self.materials.get(&id).unwrap()
    }
}

pub fn load_string(file_name: &str, dir: &str) -> String {
    let path = std::path::Path::new(dir)
        .join("assets")
        .join(file_name);
    let txt = std::fs::read_to_string(path);

    match txt {
        Ok(txt) => {
            txt
        }
        Err(e) => {
            panic!("Failed load_string {} {}", file_name, e);
        }
    }
}

pub fn load_binary(file_name: &str, dir: &str) -> Vec<u8> {
    let path = std::path::Path::new(dir)
        .join("assets")
        .join(file_name);
    let data = std::fs::read(path);

    match data {
        Ok(data) => {
            data
        }
        Err(e) => {
            panic!("Failed load_binary {} {}", file_name, e);
        }
    }
}
