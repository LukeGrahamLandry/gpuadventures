use crate::texture;
use crate::window::WindowContext;
use wgpu::*;
use wgpu::util::DeviceExt;
use std::mem;

impl WindowContext {
    pub(crate) fn write_buffer<T>(&self, buffer: &Buffer, data: &T) where T: BufferSendRaw {
        self.queue.write_buffer(buffer, 0, data.as_buffer_bytes());
    }

    pub(crate) fn buffer_init<R>(&self, label: &str, data: &R, usage: BufferUsages) -> Buffer where R: BufferSendRaw {
        self.device.create_buffer_init(
            &util::BufferInitDescriptor {
                label: Some(&*concat(label, "Buffer")),
                contents: data.as_buffer_bytes(),
                usage,
            }
        )
    }

    pub(crate) fn bind_group_layout_buffer(&self, label: &str, entries: &[(ShaderStages, BufferBindingType)]) -> BindGroupLayout {
        let entries: Vec<_> = entries.iter().enumerate().map(|(i, (visibility, ty))| {
            BindGroupLayoutEntry {
                binding: i as u32,
                visibility: *visibility,
                ty: BindingType::Buffer {
                    ty: *ty,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }
        }).collect();

        self.device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            entries: entries.as_slice(),
            label: Some(&*concat(label, "Bind Group Layout")),
        })
    }

    pub(crate) fn bind_group(&self, label: &str, layout: &BindGroupLayout, entries: &[BindingResource]) -> BindGroup {
        let entries: Vec<_> = entries.iter().enumerate().map(|(i, e)| {
            BindGroupEntry {
                binding: i as u32,
                resource: e.clone(),
            }
        }).collect();

        self.device.create_bind_group(&BindGroupDescriptor {
            layout,
            entries: entries.as_slice(),
            label: Some(&*concat(label, "Bind Group")),
        })
    }

    pub(crate) fn bind_group_layout_texture(&self) -> BindGroupLayout {
        self.device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        multisampled: false,
                        view_dimension: TextureViewDimension::D2,
                        sample_type: TextureSampleType::Float { filterable: true },  // same
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),   // as here
                    count: None,
                },
            ],
            label: Some("texture_bind_group_layout"),
        })
    }

    // This could go right in create_render_pipeline but maybe its good to let you reuse layouts.
    pub(crate) fn pipeline_layout(&self, bind_group_layouts: &[&BindGroupLayout]) -> PipelineLayout{
        self.device.create_pipeline_layout(
            &PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts,
                push_constant_ranges: &[],
            }
        )
    }

    pub(crate) fn compute_pipeline(&self, label: &str, layout: &PipelineLayout, shader: &str) -> ComputePipeline {
        let shader = self.device.create_shader_module(ShaderModuleDescriptor {
            label: Some(&*concat(label, "Compute Shader")),
            source: ShaderSource::Wgsl(shader.into()),
        });
        self.device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some(&*concat(label, "Compute Pipeline")),
            layout: Some(layout),
            module: &shader,
            entry_point: "cs_main",
        })
    }

    pub(crate) fn render_pipeline(&self, label: &str, layout: &PipelineLayout, vertex_layouts: &[VertexBufferLayout], shader: &str) -> RenderPipeline {
        let shader = self.device.create_shader_module(ShaderModuleDescriptor {
            label: Some(&*concat(label, "Render Shader")),
            source: ShaderSource::Wgsl(shader.into()),
        });
        self.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(&*concat(label, "Render Pipeline")),
            layout: Some(layout),
            vertex: VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: vertex_layouts,
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(ColorTargetState {
                    format: self.config.format,
                    blend: Some(BlendState::REPLACE),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: FrontFace::Ccw,
                cull_mode: Some(Face::Back),
                polygon_mode: PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(DepthStencilState {
                format: texture::Texture::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: CompareFunction::Less,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
        })
    }

    pub(crate) fn command_encoder(&self, label: &str) -> CommandEncoder {
        self.device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some(&*concat(label, "Command Encoder")),
        })
    }

    pub(crate) fn render_pass<'f>(&self, encoder: &'f mut CommandEncoder, screen_texture: &'f TextureView, depth_texture: &'f TextureView) -> RenderPass<'f> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: screen_texture,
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
                view: depth_texture,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: true,
                }),
                stencil_ops: None,
            }),
        })
    }
}

/// Marker for a type that transmute_to_bytes can directly called on and be sent to the gpu in a buffer.
/// Must be a repr(C) struct, already in the order expected by the shader, with no pointers.
pub trait BufferSendRaw: Sized + 'static {
    fn as_buffer_bytes(&self) -> &[u8] {
        ref_to_bytes(self)
    }

    // TODO: i should be able to make this derivable and get the types that way.
    //       and take a shader location for the VertexAttribute so you can use the same struct in different pipelines.
    //       even generate the wgsl struct with a macro?
    const ATTRIBS: Option<&'static [VertexAttribute]>;

    fn desc<'a>(step: VertexStepMode) -> VertexBufferLayout<'a> {
        match Self::ATTRIBS {
            None => {
                panic!("Cannot create VertexBufferLayout when BufferSendRaw::ATTRIBS is None");
            }
            Some(attributes) => {
                VertexBufferLayout {
                    array_stride: mem::size_of::<Self>() as BufferAddress,
                    step_mode: step,
                    attributes
                }
            }
        }
    }

    fn desc_inst<'a>() -> VertexBufferLayout<'a> {
        Self::desc(VertexStepMode::Instance)
    }

    fn desc_vert<'a>() -> VertexBufferLayout<'a> {
        Self::desc(VertexStepMode::Vertex)
    }
}

pub trait AsBufferSend<T: BufferSendRaw> {
    fn as_raw(&self) -> T;
}

impl<T, R> AsBufferSend<Vec<R>> for Vec<T> where T: AsBufferSend<R>, R: BufferSendRaw {
    // dont convert to raw bytes boxed slice then put those in a vec then try to convert that whole thing to raw bytes.
    // that makes sense, boxed slices are pointers, not inlined into the vec
    fn as_raw(&self) -> Vec<R> {
        self.iter().map(|obj| obj.as_raw()).collect()
    }
}

// T: !Vec<_> (nested = crash)
impl<T> BufferSendRaw for Vec<T> where T: BufferSendRaw {
    fn as_buffer_bytes(&self) -> &[u8] {
        slice_to_bytes(self.as_slice())
    }

    // can be used for storage buffers but not vertex buffers
    const ATTRIBS: Option<&'static [VertexAttribute]> = None;
}

fn slice_to_bytes<T: Sized + BufferSendRaw>(p: &[T]) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (p as *const [T]) as *const u8,
            core::mem::size_of::<T>() * p.len(),
        )
    }
}

fn ref_to_bytes<T: Sized + BufferSendRaw>(p: &T) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (p as *const T) as *const u8,
            core::mem::size_of::<T>(),
        )
    }
}

fn concat<'a>(a: &'a str, b: &'a str) -> String {
    let s = String::from(a) + " " + b;
    s
}
