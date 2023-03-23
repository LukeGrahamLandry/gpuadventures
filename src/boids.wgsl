struct Boid {
    position: vec4<f32>,
    velocity: vec4<f32>
};

struct BoundingSphere {
    data: vec4<f32>,  // (cx, cy, cz, r)
};

//struct BoidsConfig {
//
//}

@group(0) @binding(0)
var<storage, read> boids_in: array<Boid>;

@group(0) @binding(1)
var<storage, read_write> boids_out: array<Boid>;

@compute @workgroup_size(64)
fn step_boid(@builtin(global_invocation_id) global_id : vec3<u32>, @builtin(local_invocation_id) local_id : vec3<u32>) {
    let my_index = global_id.x;
    let count = arrayLength(&boids_in);
    if (my_index >= count) {
        return;
    }

    var my_position: vec4<f32> = boids_in[my_index].position;

    let bounds = 50.0;
    let clamp_bounds = bounds + 5.0;
    my_position = clamp(my_position, vec4<f32>(-clamp_bounds, 0.0, -clamp_bounds, 1.0), vec4<f32>(clamp_bounds, clamp_bounds * 2.0, clamp_bounds, 1.0));


    var separation_dir: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var sum_positions: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var sum_directions: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var near_count: u32 = 0u;
    var i: u32 = 0u;
    var collide: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    for (i=0u;i<count;i++){
        let other = boids_in[i];

        let dist = distance(my_position, other.position);

        if (dist <= 0.00001) { continue; }

        // bounce off other boids
        if (dist < 0.5 && i != my_index) {
            collide += normalize(my_position - other.position) / dist;
        }

        if (i == 0u && my_index != 0u && (my_index % 3u == 0u)) {
            // collide += normalize(my_position - other.position) / dist;
            var towards = normalize(other.position - my_position);
            separation_dir += towards;
        }

        // steer away from other boids
        if (dist < 10.0 && i != my_index) {
            var away = normalize(my_position - other.position) / dist;
            separation_dir += away;
        }

        if (dist < 25.0) {
            // go towards the average position
            sum_positions += other.position;
            // steer towards the average direction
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

    var delta_velocity: vec4<f32> = (separation_dir * 0.2) + (towards_dir * 0.15) + (align_dir * 0.001);

    if (length(collide) > 0.1){
        delta_velocity += collide;
    }

    var new_velocity: vec4<f32> = (my_direction * 1.0) + (delta_velocity * 0.2);
    new_velocity = clamp(new_velocity, vec4<f32>(-1.0, -1.0, -1.0, 0.0), vec4<f32>(1.0, 1.0, 1.0, 0.0));

    if ((new_velocity.x < 0.0 && my_position.x < -bounds) || (new_velocity.x > 0.0 && my_position.x > bounds)) {
        new_velocity.x *= -1.0;
    }

    if ((new_velocity.y < 0.0 && my_position.y < 0.0) || (new_velocity.y > 0.0 && my_position.y > (bounds * 2.0))) {
        new_velocity.y *= -1.0;
    }

    if ((new_velocity.z < 0.0 && my_position.z < -bounds) || (new_velocity.z > 0.0 && my_position.z > bounds)) {
        new_velocity.z *= -1.0;
    }

    if (length(new_velocity) < 0.1) {
        new_velocity *= 4.0;
    }

    boids_out[my_index].velocity = new_velocity;
    boids_out[my_index].position = my_position + new_velocity;
}
