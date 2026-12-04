//! 使用同一个排序队列和物理片段；Gizmo三角按原Overlay域额外覆盖。
use super::super::{SceneRenderer, materials::MaterialGpuCache};
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{uploads::FrameUploads, views::FrameView},
    production::RenderWorkStats,
};

impl SceneRenderer {
    pub(super) fn draw_reactive_surfaces<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        view: &FrameView,
        program: &'a super::pipeline::ReactiveProgram,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let transparent = super::super::mesh::transparent::ordered_for_view(
            &self.mesh,
            &view.camera,
            view.visibility_distance,
        );
        let glass = super::super::mesh::transparent::ordered_glass_for_view(
            &self.mesh,
            &view.camera,
            view.visibility_distance,
        );
        for draw in transparent.iter().chain(&glass) {
            let batch = &self.mesh.batches[draw.batch];
            if !batch.draw_domain.visible_in(view.profile)
                || (style == CanvasDisplayStyle::Wireframe && !batch.always_shaded)
            {
                continue;
            }
            let program = self
                .temporal_reactive
                .program_for(batch.wind_recipe.is_some(), program);
            work.resource_bind_calls +=
                self.bind_wind_scene(pass, uploads, batch.wind_recipe, view.output_slot, false);
            pass.set_pipeline(
                &program.surfaces[usize::from(batch.double_sided) * 2
                    + usize::from(self.skin_mirrored(draw.batch, batch.mirrored))],
            );
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            for fragment in self.mesh.base_fragments[draw.batch].clone() {
                let geometry = &self.mesh.base_bins[fragment as usize].geometry;
                if geometry.triangles.is_empty() {
                    continue;
                }
                self.geometry_pages.bind(geometry.page, pass, uploads);
                pass.draw_indexed(
                    geometry.triangles.clone(),
                    0,
                    draw.instance..draw.instance + 1,
                );
                work.geometry_page_bind_calls += 1;
                work.indexed(geometry.triangles.end - geometry.triangles.start, 1, false);
            }
            work.resource_bind_calls += 1;
            work.pipeline_bind_calls += 1;
        }
        work += self.draw_reactive_tools(pass, materials, uploads, style, view, program);
        work
    }
}
