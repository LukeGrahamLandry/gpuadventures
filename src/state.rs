use nalgebra::{Matrix, Matrix4, Matrix4x5, Point3, Quaternion, Rotation3, Transform3, Unit, UnitQuaternion, Vector3, Vector4};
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
}

const NUM_INSTANCES_PER_ROW: u32 = 10;
const SPACE_BETWEEN: f32 = 3.0;

impl App for State {
    fn new(mut ctx: WindowContext) -> Self {
        let diffuse_bytes = include_bytes!("../assets/happy_little_tree.png");
        let diffuse_texture = texture::Texture::from_bytes(&ctx.device, &ctx.queue, diffuse_bytes, "happy_little_tree.png").unwrap();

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
                    visibility: wgpu::ShaderStages::VERTEX,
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

        let render_pipeline_layout = ctx.device.create_pipeline_layout(
            &wgpu::PipelineLayoutDescriptor {
                label: Some("Render Pipeline Layout"),
                bind_group_layouts: &[
                    &texture_bind_group_layout,
                    &camera_bind_group_layout,
                ],
                push_constant_ranges: &[],
            }
        );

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
                    UnitQuaternion::from_axis_angle(&Unit::new_normalize(position), 45.0_f32.to_radians())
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

        let render_pipeline = ctx.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[
                    ModelVertex::desc(),
                    Instance::desc()
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: ctx.config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: texture::Texture::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(), 
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
        });

        let camera = Camera {
            // position the camera one unit up and 2 units back
            // +z is out of the screen
            eye: Point3::new(0.0, 1.0, 2.0),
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
            obj_model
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
            let frame_shift = Vector4::new(0.0, if self.ctx.timer.frame_count / ((i as i32) + 1) % 2 == 0 { 0.01 } else { -0.01 }, 0.0, 0.0);
            inst.rotation *= frame_rot;
            inst.position -= frame_shift;
            Instance::to_raw(inst)
        }).collect::<Vec<_>>();

        self.ctx.queue.write_buffer(&self.instance_buffer, 0, as_raw_bytes(&instance_data.into_boxed_slice()));
    }


    fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        let output = self.ctx.surface.get_current_texture()?;
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.ctx.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        });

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
            render_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
            self.obj_model.draw_instanced(&mut render_pass, 0..self.instances.len() as _, &self.camera_bind_group);
        }

        self.ctx.queue.submit(std::iter::once(encoder.finish()));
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
