pub mod model;
pub mod pipeline;
pub mod render;
pub mod resources;
pub mod texture;
pub mod window;
pub mod controller;
pub mod objects;
pub mod collections;

pub fn run_tests(ctx: std::rc::Rc<window::WindowContext>) {
    collections::buffer_vec::tests::buffer_array_push_remove_set(ctx.clone());
}
