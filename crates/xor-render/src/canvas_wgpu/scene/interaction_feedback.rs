//! 当前选区/预选的纯显示批次：复用原共享几何/实例与同一HDR pass。
use super::{SceneRenderer, mesh::SceneDrawDomain};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{uploads::FrameUploads, views::FrameView},
    production::RenderWorkStats,
};
impl SceneRenderer {
    pub(super) fn draw_interaction_feedback<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        view: &FrameView,
    ) -> RenderWorkStats {
        if view.profile == RenderCanvasProfile::Game || !view.editor_interaction() {
            return Default::default();
        }
        let materials = self.materials.as_ref().expect("同版反馈材质库");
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
                if !geometry.triangles.is_empty() {
                    pass.set_pipeline(
                        self.pipelines
                            .feedback_face
                            .as_ref()
                            .expect("反馈程序已联合准入"),
                    );
                    pass.draw_indexed(geometry.triangles.clone(), 0, batch.instances.clone());
                    work.pipeline_bind_calls += 1;
                    work.indexed(
                        geometry.triangles.end - geometry.triangles.start,
                        batch.instances.end - batch.instances.start,
                        false,
                    );
                }
                if !geometry.edges.is_empty() {
                    pass.set_pipeline(&self.pipelines.highlight_edges);
                    pass.draw_indexed(geometry.edges.clone(), 0, batch.instances.clone());
                    work.pipeline_bind_calls += 1;
                    work.indexed(
                        geometry.edges.end - geometry.edges.start,
                        batch.instances.end - batch.instances.start,
                        true,
                    );
                }
            }
        }
        work
    }
}
