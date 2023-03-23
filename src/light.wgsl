struct Camera {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0)
var<uniform> camera: Camera;

struct PointLight {
    @location(5) position: vec4<f32>,
    @location(6) colour: vec4<f32>,
}

struct VertexInput {
    @location(0) vert_position: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) colour: vec4<f32>,
};

@vertex
fn vs_main(model: VertexInput, light: PointLight) -> VertexOutput {
    let scale = 0.25;
    var out: VertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>((model.vert_position * scale + light.position).xyz, 1.0);
    out.colour = light.colour;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(in.colour.xyz, 1.0);
}
