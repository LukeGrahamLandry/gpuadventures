struct CameraUniform {
    view_proj: mat4x4<f32>,
    view_pos: vec4<f32>
};

@group(1) @binding(0)
var<uniform> camera: CameraUniform;

struct PointLight {
    position: vec4<f32>,
    colour: vec4<f32>,
}
@group(2) @binding(0)
var<storage, read> lights: array<PointLight>;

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
    @location(1) tint_colour: vec4<f32>,
    @location(2) world_position: vec4<f32>,
    @location(3) world_normal: vec4<f32>,
}

@vertex
fn vs_main(
    model: VertexInput,
    instance: BoidInstanceInput,
    @builtin(vertex_index) in_vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOutput {
    var out: VertexOutput;
    let scale = 0.5;

    out.world_normal = model.normal_vec;
    var world_position: vec4<f32> = instance.position + (vec4<f32>(model.world_position.xyz * scale, 1.0));
    out.world_position = world_position;
    out.clip_position = camera.view_proj * world_position;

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
    // let object_colour = textureSample(t_diffuse, s_diffuse, in.tex_coords) + in.tint_colour;
    let object_colour = in.tint_colour;

    let m_ambient = 0.03;
    let m_diffuse = 0.8;
    let m_specular = 0.1;
    let m_shiny = 200.0;

    let light_count = arrayLength(&lights);
    var total_colour = vec4(0.0, 0.0, 0.0, 0.0);
    for (var i=0u; i<light_count; i++){
        let light = lights[i];
        let base_colour = object_colour * light.colour;

        let light_dir = normalize(light.position.xyz - in.world_position.xyz);

        let diffuse_factor = max(dot(in.world_normal.xyz, light_dir), 0.0);
        total_colour += base_colour * diffuse_factor * m_diffuse;

        let view_dir = normalize(camera.view_pos.xyz - in.world_position.xyz);
        let half_dir = normalize(view_dir + light_dir);
        let specular_factor = pow(max(dot(in.world_normal.xyz, half_dir), 0.0), m_shiny);
        total_colour += light.colour * specular_factor * m_specular;
    }

    total_colour += object_colour * m_ambient;


    return total_colour;
}
