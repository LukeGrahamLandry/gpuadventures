use nalgebra::{Point4, Unit, UnitQuaternion, Vector3};
use wgpu::RenderPipeline;

use engine::model::ModelVertex;
use engine::render::{FrameRenderContext, PointLight, RenderSystem};
use engine::window::WindowContext;
use engine::collections::BufferSendRaw;
use engine::resources::ModelId;

pub(crate) struct LightsSystem {
    model: ModelId,
    light_render_pipeline: RenderPipeline,
}

impl LightsSystem {
    pub(crate) fn new(ctx: &mut WindowContext, renderer: &mut RenderSystem) -> Self {
        let model = renderer.load_model(ctx, "cube.obj", env!("OUT_DIR"));

        let light_render_pipeline = ctx.render_pipeline(
            "light",
            &ctx.pipeline_layout(&[&renderer.camera.camera_bind_group_layout]),
            &[ModelVertex::desc_vert(), PointLight::desc_inst()], include_str!("../shaders/light.wgsl")
        );

        LightsSystem {
            model,
            light_render_pipeline
        }
    }

    pub(crate) fn update(&self, ctx: &mut WindowContext, renderer: &mut RenderSystem) {
        let old_position: Point4<_> = renderer.lights[0].position.into();
        let old_position = old_position.xyz();
        let light_rotation = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)), 1.0_f32.to_radians());
        let new_position = light_rotation * old_position;
        renderer.lights[0].position = [new_position.x, new_position.y, new_position.z, 0.0];
        ctx.write_buffer(&renderer.lights_buffer, &renderer.lights);
    }

    // not using the normal draw functions cause the light shader has different layout.
    pub(crate) fn render<'f>(&'f mut self, frame: &mut FrameRenderContext<'f>) {
        let obj_model = frame.renderer.models.get_model(self.model);
        frame.render_pass.set_pipeline(&self.light_render_pipeline);
        frame.render_pass.set_vertex_buffer(0, obj_model.meshes[0].vertex_buffer.slice(..));
        frame.render_pass.set_index_buffer(obj_model.meshes[0].index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        frame.render_pass.set_vertex_buffer(1, frame.renderer.lights_buffer.slice(..));
        frame.render_pass.set_bind_group(0, &frame.renderer.camera.camera_bind_group, &[]);
        frame.render_pass.draw_indexed(0..obj_model.meshes[0].num_elements, 0, 0..frame.renderer.lights.len() as _);
    }
}
