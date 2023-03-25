use std::fmt::Debug;
use std::mem::{size_of, transmute};
use nalgebra::{Matrix, Matrix4, Matrix4x5, Point3, Point4, Quaternion, Rotation3, Transform3, Unit, UnitQuaternion, Vector2, Vector3, Vector4};
use wgpu::{MapMode, VertexBufferLayout};
use wgpu::util::DeviceExt;
use winit::event::{DeviceEvent, ElementState, KeyboardInput, VirtualKeyCode, WindowEvent};
use crate::camera::{Camera, CameraController, FullCamera, RawCamera};
use crate::model::{Material, Model, ModelVertex, Vertex};
use crate::{resources, texture};
use crate::pipeline::{AsBufferSend, BufferSendRaw};
use crate::window::{App, WindowContext};
use noise::{NoiseFn, Perlin, Seedable, Simplex};
use crate::terrain::Chunk;

struct Instance {
    position: Vector4<f32>,
    rotation: Matrix4<f32>
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct InstanceRaw {
    translate: [f32; 4],
    rotate: [[f32; 4]; 4],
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

pub(crate) struct State {
    pub(crate) ctx: WindowContext,
    render_pipeline: wgpu::RenderPipeline,
    obj_model: Model,
    camera: FullCamera,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    instances: Vec<Instance>,
    instance_buffer: wgpu::Buffer,
    depth_texture: texture::Texture,
    boids_compute_pipeline: wgpu::ComputePipeline,
    boids_buffers: [wgpu::Buffer; 3],
    boids_bind_group: wgpu::BindGroup,
    boids_render_pipeline: wgpu::RenderPipeline,
    boids_count: usize,
    boid_model: Model,
    lights_bind_group: wgpu::BindGroup,
    lights_buffer: wgpu::Buffer,
    lights: Vec<PointLight>,
    light_render_pipeline: wgpu::RenderPipeline,
    balls_buffer: wgpu::Buffer,
    balls: Vec<Ball>,
    balls_instance_buffer: wgpu::Buffer,
    chunk: Chunk,
    chunk_model: Model,
    chunk_instance_buffer: wgpu::Buffer,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct Boid {
    position: [f32; 4],
    velocity: [f32; 4]
}

impl BufferSendRaw for Boid {
    const ATTRIBS: &'static [wgpu::VertexAttribute] =
        &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4];
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct Ball {
    position: [f32; 4],
    velocity: [f32; 4],
    radius: [f32; 4]
}

impl BufferSendRaw for Ball {
    const ATTRIBS: &'static [wgpu::VertexAttribute] =
        &wgpu::vertex_attr_array![5 => Float32x4, 6=> Float32x4, 7 => Float32x4];
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct PointLight {
    position: [f32; 4],
    colour: [f32; 4]
}

impl BufferSendRaw for PointLight {
    const ATTRIBS: &'static [wgpu::VertexAttribute] =
        &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4];
}

const NUM_INSTANCES_PER_ROW: u32 = 10;
const SPACE_BETWEEN: f32 = 5.0;

impl App for State {
    fn new(mut ctx: WindowContext) -> Self {
        let texture_bind_group_layout = ctx.bind_group_layout_texture();

        let camera_bind_group_layout = ctx.bind_group_layout_buffer("camera", &[
            (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform)
        ]);

        let lights_bind_group_layout = ctx.bind_group_layout_buffer("lights", &[
            (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Storage { read_only: true })
        ]);

        let lights = vec![PointLight { position: [3.0, 2.0, 3.0, 1.0], colour: [1.0, 1.0, 1.0, 0.0] }];

        let lights_buffer = ctx.buffer_init(
            "Lights", &lights,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX
        );

        let lights_bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &lights_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: lights_buffer.as_entire_binding(),
                }
            ],
            label: Some("lights_bind_group"),
        });

        let render_pipeline_layout = ctx.pipeline_layout(&[
            &texture_bind_group_layout,
            &camera_bind_group_layout,
            &lights_bind_group_layout,
        ]);

        let instances = (0..NUM_INSTANCES_PER_ROW).flat_map(|z| {
            (0..NUM_INSTANCES_PER_ROW).map(move |x| {
                let x = SPACE_BETWEEN * (x as f32 - NUM_INSTANCES_PER_ROW as f32 / 2.0);
                let z = SPACE_BETWEEN * (z as f32 - NUM_INSTANCES_PER_ROW as f32 / 2.0);
                let y = 0.0;

                let position: Vector3<f32> = Vector3::new(x, y,  z);

                let rotation = if position.norm() == 0.0 {
                    // this is needed so an object at (0, 0, 0) won't get scaled to zero
                    // as Quaternions can effect scale if they're not created correctly
                    UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 0.0, 1.0)), 0.0)
                } else {
                    UnitQuaternion::from_axis_angle(&Unit::new_normalize(position), (45.0_f32).to_radians())
                };

                Instance {
                    position: position.to_homogeneous(),
                    rotation: rotation.to_homogeneous(),
                }
            })
        }).collect::<Vec<_>>();

        let instance_buffer = ctx.buffer_init(
            "Instance", &instances.as_raw(),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
        );

        let depth_texture = texture::Texture::create_depth_texture(&ctx.device, &ctx.config, "depth_texture");

        let render_pipeline = ctx.render_pipeline(
            "main", &render_pipeline_layout, &[ModelVertex::desc_vert(), InstanceRaw::desc_inst()], include_str!("shader.wgsl")
        );

        let boids_render_pipeline = ctx.render_pipeline(
            "boids", &render_pipeline_layout, &[ModelVertex::desc_vert(), Boid::desc_inst()], include_str!("render_boids.wgsl")
        );

        let light_render_pipeline = ctx.render_pipeline(
            "light",
            &ctx.pipeline_layout(&[&camera_bind_group_layout]),
            &[ModelVertex::desc_vert(), PointLight::desc_inst()], include_str!("light.wgsl")
        );

        let camera = FullCamera::new(&ctx);

        let camera_buffer = ctx.buffer_init(
            "Camera", &camera.as_raw(),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST
        );

        let camera_bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &camera_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                }
            ],
            label: Some("camera_bind_group"),
        });

        let obj_model = ctx.load_model("cube.obj", &texture_bind_group_layout);
        let boid_model = ctx.load_model("teapot.obj", &texture_bind_group_layout);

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

        let empty_ball = Ball {
            position: [0.0, 0.0, 0.0, 0.0],
            velocity: [0.0, 0.0, 0.0, 0.0],
            radius: [0.0, 0.0, 0.0, 0.0],
        };

        let mut balls: Vec<Ball> = (0..50).into_iter().map(|i| empty_ball).collect();

        balls[0] = Ball {
            position: [5.0, 25.0, 5.0, 1.0],
            velocity: [0.0, 1.0, 0.0, 0.0],
            radius: [5.0, 1.0, 0.0, 0.0],
        };

        let balls_data = balls_to_instances(&balls);

        let balls_instance_buffer = ctx.buffer_init(
            "balls instances", &balls_data,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST
        );

        let balls_buffer = ctx.buffer_init(
            "boids balls", &balls,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );

        let boids_bind_group =
            ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                layout: &boids_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: boids_buffers[0].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: boids_buffers[1].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: balls_buffer.as_entire_binding(),
                    }
                ],
                label: Some("boids_bind_group"),
            });

        let boids_compute_pipeline = ctx.compute_pipeline(
            "Boids",
            &ctx.pipeline_layout(&[&boids_bind_group_layout]),
            include_str!("boids.wgsl")
        );

        let chunk = Chunk::new(Vector2::new(100, 0));
        let chunk_mesh = ctx.bake_chunk_model(&chunk);

        let chunk_texture = texture::Texture::from_file(&ctx.device, &ctx.queue, "happy_little_tree.png");
        let chunk_bind_group = ctx.bind_group_texture(&texture_bind_group_layout, &chunk_texture);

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


        State {
            ctx,
            render_pipeline,
            camera_buffer,
            camera_bind_group,
            camera,
            instances,
            instance_buffer,
            depth_texture,
            obj_model,
            boids_compute_pipeline,
            boids_buffers,
            boids_bind_group,
            boids_render_pipeline,
            boids_count,
            boid_model,
            lights_bind_group,
            lights_buffer,
            lights,
            light_render_pipeline,
            balls_buffer,
            balls,
            balls_instance_buffer,
            chunk,
            chunk_model,
            chunk_instance_buffer
        }
    }

    fn handle_device_event(&mut self, event: &DeviceEvent) {
        self.camera.handle_device_event(event);
    }

    fn handle_window_event(&mut self, event: &WindowEvent) -> bool {
        self.camera.handle_window_event(event);
        let my_pos = self.camera.camera.position.to_homogeneous();
        // let my_pos = (self.camera.projection.calc_matrix().try_inverse().unwrap().transform_point(&Point3::origin())).to_homogeneous();
        let facing = self.camera.camera.facing().normalize();

        if let WindowEvent::KeyboardInput {
                input: KeyboardInput {
                    virtual_keycode: Some(keycode),
                    ..
                },
                ..
            } = event {
            if keycode == &VirtualKeyCode::B {
                self.balls[0] = Ball {
                    position: my_pos.into(),
                    velocity: facing.to_homogeneous().into(),
                    radius: [25.0, 1.0, 0.0, 0.0],
                };
            }
            if keycode == &VirtualKeyCode::N {
                self.balls[0] = Ball {
                    position: my_pos.into(),
                    velocity: facing.to_homogeneous().into(),
                    radius: [-25.0, 1.0, 0.0, 0.0],
                };
            }
        }

        false
    }

    fn update(&mut self) {
        self.camera.update();
        self.ctx.write_buffer(&self.camera_buffer, &self.camera.as_raw());

        let frame_rot = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)), 0.01).to_homogeneous();
        let instance_data = self.instances.iter_mut().enumerate().map(|(i, inst) | {
            // let frame_shift = Vector4::new(0.0, if self.ctx.timer.frame_count / ((i as i32) + 1) % 2 == 0 { 0.01 } else { -0.01 }, 0.0, 0.0);
            if i % 2 == 0 {
                inst.rotation *= frame_rot;
            }
            // inst.position -= frame_shift;
            inst.as_raw()
        }).collect::<Vec<_>>();

        self.ctx.write_buffer(&self.instance_buffer, &instance_data);

        // Update the light
        let old_position: Point4<_> = self.lights[0].position.into();
        let old_position = old_position.xyz();
        let light_rotation = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)), 1.0_f32.to_radians());
        let new_position = light_rotation * old_position;
        self.lights[0].position = [new_position.x, new_position.y, new_position.z, 0.0];
        self.ctx.write_buffer(&self.lights_buffer, &self.lights);

        // Update balls
        self.balls.iter_mut().for_each(|ball| {
            if ball.radius[1] == 0.0 {
                return;
            }

            let mut pos = Point4::from(ball.position);
            let mut velocity = Vector4::from(ball.velocity);

            let gravity = -0.01;
            // velocity.y += gravity;
            pos += velocity;

            if pos.y < -50.0 {
                ball.radius[1] = 0.0;
            }

            ball.position = pos.into();
            ball.velocity = velocity.into();
        });


        self.ctx.write_buffer(&self.balls_buffer, &self.balls);
    }

    fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        let output = self.ctx.surface.get_current_texture()?;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        });

        {
            // shader always reads from 0 and writes to 1
            // copy 1 to 0 to prep for a new frame.
            encoder.copy_buffer_to_buffer(&self.boids_buffers[1], 0, &self.boids_buffers[0], 0, self.boids_buffers[0].size());
            // cant read out of storage so also copy that somewhere that i can read from on the cpu
            // encoder.copy_buffer_to_buffer(&self.boids_buffers[1], 0, &self.boids_buffers[2], 0, self.boids_buffers[0].size());
        }

        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Boids compute pass"),
            });

            compute_pass.set_pipeline(&self.boids_compute_pipeline);
            compute_pass.set_bind_group(0, &self.boids_bind_group, &[]);
            assert_eq!(self.boids_count % 64, 0);
            compute_pass.dispatch_workgroups((self.boids_count as u32 / 64), 1, 1);
        }

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(
                                wgpu::Color {
                                    r: 0.1,
                                    g: 0.2,
                                    b: 0.3,
                                    a: 1.0,
                                }
                            ),
                            store: true,
                        }
                    })
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_texture.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: true,
                    }),
                    stencil_ops: None,
                }),
            });

            // draw the ground cubes
            render_pass.set_pipeline(&self.render_pipeline);
            render_pass.set_bind_group(2, &self.lights_bind_group, &[]);
            render_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
            self.obj_model.draw_instanced(&mut render_pass, 0..self.instances.len() as _, &self.camera_bind_group, &self.lights_bind_group);

            // draw the terrain
            render_pass.set_vertex_buffer(1, self.chunk_instance_buffer.slice(..));
            self.chunk_model.draw(&mut render_pass, &self.camera_bind_group, &self.lights_bind_group);

            // draw the balls as cubes
            let balls_data = balls_to_instances(&self.balls);
            self.ctx.write_buffer(&self.balls_instance_buffer, &balls_data);
            render_pass.set_vertex_buffer(1, self.balls_instance_buffer.slice(..));
            self.obj_model.draw_instanced(&mut render_pass, 0..balls_data.len() as _, &self.camera_bind_group, &self.lights_bind_group);


            // draw the boids
            render_pass.set_pipeline(&self.boids_render_pipeline);
            render_pass.set_vertex_buffer(1, self.boids_buffers[1].slice(..));
            self.boid_model.draw_instanced(&mut render_pass, 0..self.boids_count as _, &self.camera_bind_group, &self.lights_bind_group);

            // draw the lights
            render_pass.set_pipeline(&self.light_render_pipeline);
            render_pass.set_vertex_buffer(0, self.obj_model.meshes[0].vertex_buffer.slice(..));
            render_pass.set_index_buffer(self.obj_model.meshes[0].index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.set_vertex_buffer(1, self.lights_buffer.slice(..));
            render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
            render_pass.draw_indexed(0..self.obj_model.meshes[0].num_elements, 0, 0..self.lights.len() as _);
        }

        self.ctx.queue.submit(std::iter::once(encoder.finish()));

        output.present();

        Ok(())
    }

    fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if self.ctx.resize(new_size) {
            self.depth_texture = texture::Texture::create_depth_texture(&self.ctx.device, &self.ctx.config, "depth_texture");
            self.camera.resize(new_size);
        }
    }

    fn ctx(&mut self) -> &mut WindowContext {
        &mut self.ctx
    }
}

fn balls_to_instances(balls: &Vec<Ball>) -> Vec<InstanceRaw> {
    balls.iter().map(|ball| {
        InstanceRaw {
            translate: if ball.radius[1] != 0.0 { [ball.position[0], ball.position[1], ball.position[2], 0.0] } else { [0.0, -50.0, 0.0, 0.0] },
            rotate: Matrix4::identity().into(),
        }
    }).collect()
}
