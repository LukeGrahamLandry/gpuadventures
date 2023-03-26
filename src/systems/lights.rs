use wgpu::{RenderPass, RenderPipeline};
use crate::model::{Model, ModelVertex};
use crate::pipeline::BufferSendRaw;
use crate::render::{PointLight, RenderSystem};
use crate::window::WindowContext;

pub(crate) struct LightsSystem {
    obj_model: Model,
    light_render_pipeline: RenderPipeline,
}

impl LightsSystem {
    pub(crate) fn new(ctx: &mut WindowContext, renderer: &RenderSystem) -> Self {
        let obj_model = ctx.load_model("cube.obj", &renderer.texture_bind_group_layout);

        let light_render_pipeline = ctx.render_pipeline(
            "light",
            &ctx.pipeline_layout(&[&renderer.camera.camera_bind_group_layout]),
            &[ModelVertex::desc_vert(), PointLight::desc_inst()], include_str!("../shaders/light.wgsl")
        );

        LightsSystem {
            obj_model,
            light_render_pipeline
        }
    }

    pub(crate) fn render<'app>(&'app self, render_pass: &mut RenderPass<'app>, renderer: &'app RenderSystem) {
        render_pass.set_pipeline(&self.light_render_pipeline);
        render_pass.set_vertex_buffer(0, self.obj_model.meshes[0].vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.obj_model.meshes[0].index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        render_pass.set_vertex_buffer(1, renderer.lights_buffer.slice(..));
        render_pass.set_bind_group(0, &renderer.camera.camera_bind_group, &[]);
        render_pass.draw_indexed(0..self.obj_model.meshes[0].num_elements, 0, 0..renderer.lights.len() as _);
    }
}
