struct Boid {
    position: vec4<f32>,
    velocity: vec4<f32>
};

//struct BoidsConfig {
//
//}

@group(0) @binding(0)
var<storage, read> boids_in: array<Boid>;

@group(0) @binding(1)
var<storage, read_write> boids_out: array<Boid>;

@compute @workgroup_size(64, 1)
fn step_boid(@builtin(global_invocation_id) global_id : vec3<u32>) {
    let index = global_id.x;
    let stop = index >= arrayLength(&boids_in);
    if (stop) {
        return;
    }

    boids_out[index].position = boids_in[index].position + boids_in[index].velocity;
    boids_out[index].velocity = boids_in[index].velocity;
}

