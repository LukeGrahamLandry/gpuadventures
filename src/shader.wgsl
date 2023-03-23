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

struct InstanceInput {
    @location(5) translate: vec4<f32>,
    @location(6) model_matrix_0: vec4<f32>,
    @location(7) model_matrix_1: vec4<f32>,
    @location(8) model_matrix_2: vec4<f32>,
    @location(9) model_matrix_3: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
    @location(1) world_normal: vec4<f32>,
    @location(2) world_position: vec4<f32>,
}

@vertex
fn vs_main(
    model: VertexInput,
    instance: InstanceInput,
    @builtin(vertex_index) in_vertex_index: u32,
) -> VertexOutput {
    let model_matrix = mat4x4<f32>(
        instance.model_matrix_0,
        instance.model_matrix_1,
        instance.model_matrix_2,
        instance.model_matrix_3,
    );
    
    var out: VertexOutput;
    out.tex_coords = model.tex_coords;
    out.world_normal = model_matrix * model.normal_vec;
    var world_position: vec4<f32> = instance.translate + (model_matrix * vec4<f32>(model.world_position.xyz, 1.0));
    out.world_position = world_position;
    out.clip_position = camera.view_proj * world_position;
    return out;
}

// these corrispond to texture_bind_group_layout
@group(0) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(0) @binding(1)
var s_diffuse: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let m_ambient = 0.03;
    let m_diffuse = 0.8;
    let m_specular = 0.2;
    let m_shiny = 200.0;

    let object_colour = textureSample(t_diffuse, s_diffuse, in.tex_coords);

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
