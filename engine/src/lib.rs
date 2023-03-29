pub mod model;
pub mod pipeline;
pub mod render;
pub mod resources;
pub mod texture;
pub mod window;
pub mod controller;
pub mod objects;
pub mod collections;

pub fn run_tests(ctx: &mut window::WindowContext) {
    collections::buffer_vec::tests::repeatedly_push_buffer_array(ctx);
}
