use nalgebra::{Matrix4, Vector2, Vector4};
use noise::{NoiseFn, Perlin, Simplex};
use wgpu::{BindGroup, Buffer, RenderPass, SurfaceError};
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, WindowEvent};
use crate::model::{Material, Mesh, Model, ModelVertex};
use crate::pipeline::AsBufferSend;
use crate::render::{Instance, RenderSystem};
use crate::texture;
use crate::window::{App, WindowContext};

pub(crate) struct Chunk {
    pub(crate) pos: Vector2<i32>,
    pub(crate) points: ChunkPoints
}

pub(crate) struct ChunkPoints {
    heights: Vec<f32>,
    width: usize,
    world_corner: Vector2<i32>,
}

impl ChunkPoints {
    pub(crate) fn new(world_pos: Vector2<i32>, scale: f32, width: usize) -> ChunkPoints {
        let noise = Perlin::new(1);
        let mut heights = Vec::with_capacity(width * width);
        for z in 0..width {
            for x in 0..width {
                let p = [world_pos.x as f64 * width as f64 + x as f64 / 10.0, world_pos.y as f64 * width as f64 + z as f64 / 10.0];
                let h = noise.get(p);
                heights.push(h as f32 * scale);
            }
        }

        ChunkPoints {
            world_corner: world_pos,
            heights,
            width
        }
    }

    pub(crate) fn height_at(&self, world_pos: Vector2<i32>) -> f32 {
        let local_pos = (world_pos - self.world_corner);
        let (x, z) = (local_pos.x, local_pos.y);
        if x < 0 || x >= self.width as i32 || z < 0 || z >= self.width as i32 {
            panic!("{:?} not in chunk starting at {:?} with width={}", world_pos, self.world_corner, self.width);
        }
        let (x, z) = (x as usize, z as usize);
        let index = z * self.width + x;

        self.heights[index]
    }

    pub(crate) fn generate_mesh_data(&self) -> (Vec<ModelVertex>, Vec<u32>) {  // (vertex, index)
        let mut vertices = Vec::with_capacity(self.width * self.width);
        let mut indices = Vec::with_capacity(self.width * self.width * 2);

        for z in 0..self.width {
            for x in 0..self.width {
                let local_pos = Vector2::new(x as i32, z as i32);
                let world_pos = self.world_corner + local_pos;
                let h = self.height_at(world_pos);

                let pos = [world_pos.x as f32, h, world_pos.y as f32, 1.0];

                let u = (x as f32) / (self.width as f32);
                let v = (z as f32) / (self.width as f32);
                vertices.push(ModelVertex {
                    position: pos,
                    normal: [0.0, 1.0, 0.0, 0.0],
                    tex_coords: [u, v],
                });
            }
        }

        for z in 1..(self.width - 1) {
            for x in 1..(self.width - 1) {
                let top_left = (z * self.width + x) as u32;
                let top_right = top_left + 1;
                let bottom_left = ((z + 1) * self.width + x) as u32;
                let bottom_right = bottom_left + 1;

                indices.append(&mut vec![
                    top_left, bottom_left, top_right,
                    bottom_left, bottom_right, top_right,
                ])
            }
        }

        (vertices, indices)
    }
}

impl Chunk {
    pub(crate) fn new(pos: Vector2<i32>) -> Chunk {
        let points = ChunkPoints::new(pos, 5.0, 100);

        Chunk {
            pos,
            points
        }
    }
}

pub(crate) struct TerrainSystem {
    chunk_model: Model,
    chunk_instance_buffer: Buffer,
    chunk: Chunk,
}

impl TerrainSystem {
    pub(crate) fn new(ctx: &mut WindowContext, renderer: &RenderSystem) -> Self {
        let chunk = Chunk::new(Vector2::new(100, 0));
        let chunk_mesh = TerrainSystem::bake_chunk_model(ctx, &chunk);

        let chunk_texture = texture::Texture::from_file(&ctx.device, &ctx.queue, "happy_little_tree.png");
        let chunk_bind_group = ctx.bind_group_texture(&renderer.texture_bind_group_layout, &chunk_texture);

        let chunk_model = Model {
            meshes: vec![chunk_mesh],
            materials: vec![
                Material {
                    name: "chunk".to_string(),
                    diffuse_texture: chunk_texture,
                    bind_group: chunk_bind_group,
                }
            ],
        };

        let chunk_instance_buffer = ctx.buffer_init(
            "Chunk Instance", &Instance {
                position: Vector4::new(0.0, 0.0, 0.0, 0.0),
                rotation: Matrix4::identity(),
            }.as_raw(),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
        );

        TerrainSystem {
            chunk,
            chunk_model,
            chunk_instance_buffer
        }
    }

    pub(crate) fn render<'app>(&'app mut self, ctx: &'app WindowContext, render_pass: &mut RenderPass<'app>, renderer: &'app RenderSystem) {
        render_pass.set_vertex_buffer(1, self.chunk_instance_buffer.slice(..));
        self.chunk_model.draw(render_pass, &renderer.camera.camera_bind_group, &renderer.lights_bind_group);
    }

    pub(crate) fn bake_chunk_model(ctx: &WindowContext, chunk: &Chunk) -> Mesh {
        let (vertices, indices) = chunk.points.generate_mesh_data();

        let vertex_buffer = ctx.buffer_init(
            "chunk", &vertices, wgpu::BufferUsages::VERTEX
        );
        let index_buffer = ctx.buffer_init(
            "chunk", &indices, wgpu::BufferUsages::INDEX
        );

        Mesh {
            name: String::from("chunk"),
            vertex_buffer,
            index_buffer,
            num_elements: indices.len() as u32,
            material: 0,
        }
    }
}
