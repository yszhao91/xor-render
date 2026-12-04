//! 常显原生线的原Main draw；可见层在原VS处理，Unknown bounds保守留。
mod validation;
use super::SceneRenderer;
use crate::canvas_wgpu::{uploads::FrameUploads, views::FrameView};
use crate::production::RenderWorkStats;
pub(in crate::canvas_wgpu::scene) use validation::validate_material;
impl SceneRenderer {
    pub(super) fn draw_authored_lines<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        view: &FrameView,
    ) -> RenderWorkStats {
        if !self.mesh.has_authored_lines {
            return Default::default();
        }
        let materials = self.materials.as_ref().expect("同版实际材质库");
        pass.set_bind_group(
            0,
            self.light_binding(view.output_slot as usize).gpu(),
            &[self.view_uniforms.offset(view.output_slot)],
        );
        pass.set_bind_group(
            2,
            self.lighting_bindings_for_view(view.output_slot),
            self.lighting_dynamic_offsets_for_view(view.output_slot),
        );
        pass.set_pipeline(
            self.pipelines
                .authored_lines
                .as_ref()
                .expect("native真实需求须先通过原程序事务"),
        );
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            resource_bind_calls: 2,
            ..Default::default()
        };
        for (batch, geometry, instances) in self.mesh.authored_line_draws() {
            if !batch.draw_domain.visible_in(view.profile) {
                continue;
            }
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            self.geometry_pages.bind(geometry.page, pass, uploads);
            pass.draw_indexed(geometry.edges.clone(), 0, instances.clone());
            work.resource_bind_calls += 1;
            work.geometry_page_bind_calls += 1;
            work.indexed(
                geometry.edges.end - geometry.edges.start,
                instances.end - instances.start,
                true,
            );
        }
        work
    }
}
