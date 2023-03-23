use std::fmt::Debug;
use std::mem::{size_of, transmute};
use nalgebra::{Matrix, Matrix4, Matrix4x5, Point3, Point4, Quaternion, Rotation3, Transform3, Unit, UnitQuaternion, Vector3, Vector4};
use wgpu::{MapMode, VertexBufferLayout};
use wgpu::util::DeviceExt;
use winit::event::WindowEvent;
use crate::camera::{Camera, CameraController};
use crate::model::{Model, ModelVertex, Vertex};
use crate::{resources, texture};
use crate::window::{App, WindowContext};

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

impl Instance {
    // dont convert to raw bytes boxed slice then put those in a vec then try to convert that whole thing to raw bytes.
    // that makes sense, boxed slices are pointers, not inlined into the vec
    fn to_raw(&self) -> InstanceRaw {
        InstanceRaw {
            translate: self.position.into(),
            rotate: self.rotation.into()
        }
    }

    const ATTRIBS: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];

    fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        use std::mem;
        wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBS
        }
    }
}

pub(crate) struct State {
    pub(crate) ctx: WindowContext,
    render_pipeline: wgpu::RenderPipeline,
    obj_model: Model,
    camera: Camera,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    camera_controller: CameraController,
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
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct Boid {
    position: [f32; 4],
    velocity: [f32; 4]
}

impl Boid {
    const ATTRIBS: [wgpu::VertexAttribute; 2] =
        wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4];

    fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        use std::mem;
        wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBS
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct PointLight {
    position: [f32; 4],
    colour: [f32; 4]
}

impl PointLight {
    const ATTRIBS: [wgpu::VertexAttribute; 2] =
        wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4];

    fn desc<'a>() -> VertexBufferLayout<'a> {
        use std::mem;
        wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBS
        }
    }
}

const NUM_INSTANCES_PER_ROW: u32 = 10;
const SPACE_BETWEEN: f32 = 5.0;

impl App for State {
    fn new(mut ctx: WindowContext) -> Self {
        // this is the shape of the data the shader can read
        let texture_bind_group_layout =
            ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },  // same
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),   // as here
                        count: None,
                    },
                ],
                label: Some("texture_bind_group_layout"),
            });

        let shader = ctx.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let camera_bind_group_layout = ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }
            ],
            label: Some("camera_bind_group_layout"),
        });

        let lights_bind_group_layout = ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage {
                            read_only: true
                        },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }
            ],
            label: Some("lights_bind_group_layout"),
        });

        let lights = vec![PointLight { position: [3.0, 2.0, 3.0, 1.0], colour: [1.0, 1.0, 1.0, 0.0] }];

        let lights_buffer = ctx.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("lights_buffer"),
                contents: as_raw_bytes(lights.as_slice()),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX,
            }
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

        let render_pipeline_layout = ctx.create_pipeline_layout(&[
            &texture_bind_group_layout,
            &camera_bind_group_layout,
            &lights_bind_group_layout,
        ]);

        let instances = (0..NUM_INSTANCES_PER_ROW).flat_map(|z| {
            (0..NUM_INSTANCES_PER_ROW).map(move |x| {
                let x = SPACE_BETWEEN * (x as f32 - NUM_INSTANCES_PER_ROW as f32 / 2.0);
                let z = SPACE_BETWEEN * (z as f32 - NUM_INSTANCES_PER_ROW as f32 / 2.0);
                let position: Vector3<f32> = Vector3::new(x, 0.0,  z);

                let rotation = if position.is_empty() {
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

        let instance_data = instances.iter().map(&Instance::to_raw).collect::<Vec<_>>();
        let instance_buffer = ctx.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Instance Buffer"),
                contents: as_raw_bytes(&instance_data.into_boxed_slice()),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            }
        );

        let depth_texture = texture::Texture::create_depth_texture(&ctx.device, &ctx.config, "depth_texture");

        let render_pipeline = ctx.create_render_pipeline(
            "main", &render_pipeline_layout, &[ModelVertex::desc(), Instance::desc()], include_str!("shader.wgsl")
        );

        let boids_render_pipeline = ctx.create_render_pipeline(
            "boids", &render_pipeline_layout, &[ModelVertex::desc(), Boid::desc()], include_str!("render_boids.wgsl")
        );

        let light_render_pipeline = {
            let layout = ctx.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Light Pipeline Layout"),
                bind_group_layouts: &[&camera_bind_group_layout],
                push_constant_ranges: &[],
            });
            ctx.create_render_pipeline(
                "light", &layout, &[ModelVertex::desc(), PointLight::desc()], include_str!("light.wgsl")
            )
        };

        let camera = Camera {
            // position the camera one unit up and 2 units back
            // +z is out of the screen
            eye: Point3::new(0.0, 10.0, 20.0),
            // have it look at the origin
            target: Point3::new(0.0, 0.0, 0.0),
            // which way is "up"
            up: Vector3::new(0.0, 1.0, 0.0),
            aspect: ctx.config.width as f32 / ctx.config.height as f32,
            fovy: 45.0,
            znear: 0.1,
            zfar: 100.0,
        };

        let camera_buffer = ctx.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Camera Buffer"),
                contents: &camera.view_proj_bytes(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }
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

        let camera_controller = CameraController::new(0.2);

        let obj_model = ctx.load_model("cube.obj", &texture_bind_group_layout);
        let boid_model = ctx.load_model("teapot.obj", &texture_bind_group_layout);

        let boids_bind_group_layout = ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage {
                            read_only: true
                        },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage {
                            read_only: false
                        },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }
            ],
            label: Some("boids_bind_group_layout"),
        });

        let boids_count = 64 * 3;
        let mut boids = Vec::with_capacity(boids_count);

        for i in 0..boids_count {
            boids.push(Boid {
                position: [(i % 50) as f32, (i % 10) as f32 + 5.0, if i % 2 == 0 { 5.0 } else { -5.0 }, 1.0],
                velocity: [0.0, 0.0, if i % 2 == 0 { (i % 20) as f32 / -100.0} else { (i % 20) as f32 / 100.0}, 0.0],
            })
        }

        let boids_buffers = [
            ctx.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Boids Buffer One"),
                contents: as_raw_bytes(boids.as_slice()),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            }),
            ctx.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Boids Buffer Two"),
                contents: as_raw_bytes(boids.as_slice()),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::VERTEX,
            }),
            ctx.device.create_buffer_init(
            &wgpu::util::BufferInitDescriptor {
                label: Some("Boids Buffer Three"),
                contents: as_raw_bytes(boids.as_slice()),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            })
        ];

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
                    }
                ],
                label: Some("boids_bind_group"),
            });

        let boids_compute_pipeline_layout = ctx.device.create_pipeline_layout(
            &wgpu::PipelineLayoutDescriptor {
                label: Some("Boids Compute Pipeline Layout"),
                bind_group_layouts: &[
                    &boids_bind_group_layout,
                ],
                push_constant_ranges: &[],
            }
        );

        let boids_shader = ctx.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Boids Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("boids.wgsl").into()),
        });

        let boids_compute_pipeline = ctx.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Boids"),
            layout: Some(&boids_compute_pipeline_layout),
            module: &boids_shader,
            entry_point: "step_boid",
        });

        State {
            ctx,
            render_pipeline,
            camera,
            camera_buffer,
            camera_bind_group,
            camera_controller,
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
            light_render_pipeline
        }
    }

    fn input(&mut self, event: &WindowEvent) -> bool {
        self.camera_controller.process_events(event)
    }

    fn update(&mut self) {
        self.camera_controller.update_camera(&mut self.camera);
        self.ctx.queue.write_buffer(&self.camera_buffer, 0, &self.camera.view_proj_bytes());

        let frame_rot = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)), 0.01).to_homogeneous();
        let instance_data = self.instances.iter_mut().enumerate().map(|(i, inst) | {
            // let frame_shift = Vector4::new(0.0, if self.ctx.timer.frame_count / ((i as i32) + 1) % 2 == 0 { 0.01 } else { -0.01 }, 0.0, 0.0);
            if i % 2 == 0 {
                inst.rotation *= frame_rot;
            }
            // inst.position -= frame_shift;
            Instance::to_raw(inst)
        }).collect::<Vec<_>>();

        self.ctx.queue.write_buffer(&self.instance_buffer, 0, as_raw_bytes(&instance_data.into_boxed_slice()));

        // Update the light
        let old_position: Point4<_> = self.lights[0].position.into();
        let old_position = old_position.xyz();
        let light_rotation = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)), 1.0_f32.to_radians());
        let new_position = light_rotation * old_position;
        self.lights[0].position = [new_position.x, new_position.y, new_position.z, 0.0];
        self.ctx.queue.write_buffer(&self.lights_buffer, 0, as_raw_bytes(self.lights.as_slice()));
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


            render_pass.set_pipeline(&self.render_pipeline);
            render_pass.set_bind_group(2, &self.lights_bind_group, &[]);
            render_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
            self.obj_model.draw_instanced(&mut render_pass, 0..self.instances.len() as _, &self.camera_bind_group, &self.lights_bind_group);

            render_pass.set_pipeline(&self.boids_render_pipeline);
            render_pass.set_vertex_buffer(1, self.boids_buffers[1].slice(..));
            self.boid_model.draw_instanced(&mut render_pass, 0..self.boids_count as _, &self.camera_bind_group, &self.lights_bind_group);

            render_pass.set_pipeline(&self.light_render_pipeline);
            render_pass.set_vertex_buffer(0, self.obj_model.meshes[0].vertex_buffer.slice(..));
            render_pass.set_index_buffer(self.obj_model.meshes[0].index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.set_vertex_buffer(1, self.lights_buffer.slice(..));
            render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
            render_pass.draw_indexed(0..self.obj_model.meshes[0].num_elements, 0, 0..self.lights.len() as _);
        }

        self.ctx.queue.submit(std::iter::once(encoder.finish()));


        // let one_boid_size = size_of::<Boid>() as u64;
        // let buffer_view = self.boids_buffers[2].slice(..);
        //
        // buffer_view.map_async(MapMode::Read, |result| {});
        // self.ctx.device.poll(wgpu::Maintain::Wait);
        //
        // let boid_buffer = buffer_view.get_mapped_range();
        // let first_boid_bytes = boid_buffer.as_ref();
        // let mut fixed: [u8; 32] = [0; 32];
        // fixed[..32].copy_from_slice(&first_boid_bytes[..32]);
        //
        // let first_boid: Boid = unsafe { transmute(fixed) };
        // println!("{:?}", first_boid);

        // drop(boid_buffer);
        // self.boids_buffers[2].unmap();

        output.present();

        Ok(())
    }

    fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if self.ctx.resize(new_size) {
            self.depth_texture = texture::Texture::create_depth_texture(&self.ctx.device, &self.ctx.config, "depth_texture");
        }
    }

    fn ctx(&mut self) -> &mut WindowContext {
        &mut self.ctx
    }
}

pub fn as_raw_bytes<T: Sized>(p: &[T]) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (p as *const [T]) as *const u8,
            core::mem::size_of::<T>() * p.len(),
        )
    }
}
