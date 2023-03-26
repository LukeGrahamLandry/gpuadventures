use crate::state::State;
use crate::window::{App, WindowContext};

mod state;
mod texture;
mod window;
mod model;
mod resources;
mod pipeline;
mod systems;
mod render;
mod controller;

fn main() {
    env_logger::init();
    pollster::block_on(WindowContext::run(State::new));
}
