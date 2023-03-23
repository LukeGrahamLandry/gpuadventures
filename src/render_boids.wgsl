struct CameraUniform {
    view_proj: mat4x4<f32>,
};

@group(1) @binding(0)
var<uniform> camera: CameraUniform;


struct VertexInput {
    @location(0) world_position: vec4<f32>,
    @location(1) normal_vec: vec4<f32>,
    @location(2) tex_coords: vec2<f32>,
};

struct BoidInstanceInput {
    @location(5) position: vec4<f32>,
    @location(6) velocity: vec4<f32>,
    
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
    @location(1) tint_colour: vec4<f32>
}

@vertex
fn vs_main(
    model: VertexInput,
    instance: BoidInstanceInput,
    @builtin(vertex_index) in_vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOutput {

    var out: VertexOutput;
    out.clip_position = camera.view_proj * (instance.position + (vec4<f32>(model.world_position.xyz, 1.0)));
    out.tex_coords = model.tex_coords;
    if (instance_index == 0u) {
        out.tint_colour = vec4<f32>(0.0, 0.0, 0.3, 0.0);
    } else if (instance_index % 3u == 0u) {
       out.tint_colour = vec4<f32>(0.0, 0.3, 0.0, 0.0);
   } else {
        out.tint_colour = vec4<f32>(0.3, 0.0, 0.0, 0.0);
    }
    return out;
}

// these corrispond to texture_bind_group_layout
@group(0) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(0) @binding(1)
var s_diffuse: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(t_diffuse, s_diffuse, in.tex_coords) + in.tint_colour;
}
