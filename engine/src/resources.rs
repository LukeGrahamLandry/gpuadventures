use std::collections::HashMap;
use std::rc::Rc;
use wgpu::BindGroupLayout;
use crate::model::{Material, Model};
use crate::texture::Texture;
use crate::window::WindowContext;

// TODO: make sure its not doing shit to hash my u64 cause i dont care, i already just picked a random number
#[derive(Eq, PartialEq, Hash, Copy, Clone, Debug)]
pub struct ModelId(u64);

#[derive(Eq, PartialEq, Hash, Copy, Clone, Debug)]
pub struct MaterialId(u64);

enum ResourceId {
    Material(MaterialId),
    Model(ModelId)
}

pub struct ResourceLoader {
    pub(crate) ctx: Rc<WindowContext>,
    pub(crate) texture_bind_group_layout: BindGroupLayout,
    models: HashMap<ModelId, Model>,
    materials: HashMap<MaterialId, Material>,
    paths: HashMap<String, ResourceId>
}

impl ResourceLoader {
    pub fn new(ctx: Rc<WindowContext>, texture_bind_group_layout: BindGroupLayout) -> ResourceLoader{
        ResourceLoader {
            ctx,
            texture_bind_group_layout,
            models: Default::default(),
            materials: Default::default(),
            paths: Default::default(),
        }
    }

    /// Loads a model from a .obj file.
    /// Results are cached by filename so it's free to load the same model multiple times.
    pub fn load_model(&mut self, obj_file_name: &str, dir: &str) -> ModelId {
        let key = String::from(obj_file_name) + dir;
        let model = self.paths.get(&key);
        match model {
            None => {
                let model = Model::from_file(self, obj_file_name, dir);
                let id = ModelId(fastrand::u64(0..u64::MAX));
                self.models.insert(id, model);
                self.paths.insert(key, ResourceId::Model(id));
                id
            }
            Some(model) => {
                match model {
                    ResourceId::Model(id) => { *id },
                    _ => {
                        panic!("{}/{} was already loaded but not a model file", dir, obj_file_name);
                    }
                }
            }
        }
    }

    /// Loads a texture from an image file.
    /// Results are cached by filename so it's free to load the same texture multiple times.
    pub fn load_texture(&mut self, file_name: &str, dir: &str) -> MaterialId {
        let key = String::from(file_name) + dir;
        let model = self.paths.get(&key);
        match model {
            None => {
                let diffuse_texture = Texture::from_file(&self.ctx.device, &self.ctx.queue, file_name, dir);
                let bind_group = self.ctx.bind_group_texture(&self.texture_bind_group_layout, &diffuse_texture);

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
                        panic!("{}/{} was already loaded but not a texture file", dir, file_name);
                    }
                }
            }
        }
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
    println!("loading {}...", file_name);
    let path = std::path::Path::new(dir)
        .join("assets")
        .join(file_name);
    let txt = std::fs::read_to_string(path);

    match txt {
        Ok(txt) => {
            txt
        }
        Err(e) => {
            panic!("Failed load_string {}/{}", file_name, e);
        }
    }
}

pub fn load_binary(file_name: &str, dir: &str) -> Vec<u8> {
    println!("loading {}...", file_name);
    let path = std::path::Path::new(dir)
        .join("assets")
        .join(file_name);
    let data = std::fs::read(path);

    match data {
        Ok(data) => {
            data
        }
        Err(e) => {
            panic!("Failed load_binary {}/{}", file_name, e);
        }
    }
}
