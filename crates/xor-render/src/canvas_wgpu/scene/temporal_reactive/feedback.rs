//! 反馈颜色沿同一深度覆盖原Reactive附件，避免TAA把旧选区拖成历史残影。
use super::super::{SceneRenderer, materials::MaterialGpuCache, mesh::SceneDrawDomain};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{uploads::FrameUploads, views::FrameView},
    production::RenderWorkStats,
};
impl SceneRenderer {
    pub(super) fn draw_reactive_feedback<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        view: &FrameView,
        program: &'a super::pipeline::ReactiveProgram,
    ) -> RenderWorkStats {
        if view.profile == RenderCanvasProfile::Game || !view.editor_interaction() {
            return Default::default();
        }
        let mut work = RenderWorkStats::default();
        for (at, batch) in self
            .mesh
            .batches
            .iter()
            .enumerate()
            .filter(|(_, b)| b.draw_domain == SceneDrawDomain::VisualFeedback)
        {
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            work.resource_bind_calls += 1;
            for bin in self.mesh.base_fragments[at].clone() {
                let geometry = &self.mesh.base_bins[bin as usize].geometry;
                self.geometry_pages.bind(geometry.page, pass, uploads);
                work.geometry_page_bind_calls += 1;
                for (indices, edge) in [(&geometry.triangles, false), (&geometry.edges, true)] {
                    if indices.is_empty() {
                        continue;
                    }
                    pass.set_pipeline(if edge {
                        &program.edges[0]
                    } else {
                        &program.surfaces[2]
                    });
                    pass.draw_indexed(indices.clone(), 0, batch.instances.clone());
                    work.pipeline_bind_calls += 1;
                    work.indexed(
                        indices.end - indices.start,
                        batch.instances.end - batch.instances.start,
                        edge,
                    );
                }
            }
        }
        work
    }
}
