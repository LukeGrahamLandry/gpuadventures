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
    let my_index = global_id.x;
    let count = arrayLength(&boids_in);
    if (my_index >= count) {
        return;
    }

    var my_position: vec4<f32> = boids_in[my_index].position;

    let bounds = 50.0;
    if (length(my_position.xyz) > bounds) {
        my_position = clamp(-my_position, vec4<f32>(-bounds, -bounds, -bounds, 1.0), vec4<f32>(bounds, bounds, bounds, 0.0));
    }

    var separation_dir: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var sum_positions: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var sum_directions: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var near_count: u32 = 0u;
    var i: u32 = 0u;
    for (i=0u;i<count;i++){
        let other = boids_in[i];

        let dist = distance(my_position, other.position);
        if (dist < 10.0 && dist > 0.0 && i != my_index) {
            var away = normalize(my_position - other.position) / dist;
            separation_dir += away;
        }

        if (dist < 25.0 && dist > 0.0) {
            sum_positions += other.position;
            sum_directions += other.velocity;
            near_count += 1u;
        }
    }

    let average_position = sum_positions / (f32(near_count));  // one lone boid includes itself so never devides by 0
    var towards_dir: vec4<f32> = normalize(average_position - my_position);

    let my_direction = boids_in[my_index].velocity;
    let average_direction = sum_directions / (f32(near_count));
    let align_target_position = my_position + average_direction;
    var align_dir: vec4<f32> = normalize(align_target_position - my_position);

    towards_dir = clamp(towards_dir, vec4<f32>(-1.0, -1.0, -1.0, 0.0), vec4<f32>(1.0, 1.0, 1.0, 0.0));
    separation_dir = clamp(separation_dir, vec4<f32>(-1.0, -1.0, -1.0, 0.0), vec4<f32>(1.0, 1.0, 1.0, 0.0));
    align_dir = clamp(align_dir, vec4<f32>(-1.0, -1.0, -1.0, 0.0), vec4<f32>(1.0, 1.0, 1.0, 0.0));

    let delta_velocity = (separation_dir * 0.25) + (towards_dir * 0.05) + (align_dir * 0.01);
    var new_velocity: vec4<f32> = (my_direction * 0.999) + (delta_velocity * 0.8);
    new_velocity = clamp(new_velocity, vec4<f32>(-1.0, -1.0, -1.0, 0.0), vec4<f32>(1.0, 1.0, 1.0, 0.0));

    boids_out[my_index].velocity = new_velocity;
    boids_out[my_index].position = my_position + new_velocity;
}
