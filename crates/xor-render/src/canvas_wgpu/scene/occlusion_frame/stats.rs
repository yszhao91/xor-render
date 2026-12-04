//! 仅真实encode后标recorded；NoRender保留费用，但不继承旧帧执行事件。
use super::super::SceneRenderer;
use crate::production::OcclusionProducerDiagnostics;

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn update_occlusion_diagnostics(&mut self) {
        let s: super::super::occlusion::OcclusionProducerStats = self.occlusion.stats();
        self.diagnostics.occlusion_producer = OcclusionProducerDiagnostics {
            recorded: s.recorded,
            enabled: s.enabled,
            query_enabled: self.occlusion_consumer.recorded_views() != 0,
            query_view_count: self.occlusion_consumer.recorded_views(),
            unsupported_reason: self
                .occlusion_consumer
                .unsupported_reason
                .or(s.unsupported_reason)
                .map(str::to_owned),
            view_count: s.view_count,
            seed_candidates: s.seed_candidates,
            seed_bins: s.seed_bins,
            seed_index_work_bound: s.seed_index_work_bound,
            catalog_revision: self.occlusion_mesh_revision,
            current_capacity_bytes: s.current_capacity_bytes
                + self.occlusion_consumer.current_uniform_bytes(),
            live_capacity_bytes: s.live_capacity_bytes,
            retained_capacity_bytes: s.live_capacity_bytes.saturating_sub(
                s.current_capacity_bytes + self.occlusion_consumer.current_uniform_bytes(),
            ),
            budget_bytes: s.budget_bytes,
        };
    }
}
