//! 只投影本次原缓存事实，不为诊断扫描资产或等待GPU。
use super::SceneRenderer;
impl SceneRenderer {
    pub(super) fn update_texture_streaming_diagnostics(&mut self) {
        let s = self.texture_streaming_stats();
        self.diagnostics.texture_streaming =
            crate::production::MaterialTextureStreamingDiagnostics {
                recorded: true,
                queued_sources: s.queued_sources,
                pending_candidates: s.pending_candidates,
                ready_candidates: s.ready_candidates,
                candidate_bytes: s.candidate_bytes,
                new_padded_copy_bytes: s.new_padded_copy_bytes,
                replayed_copy_bytes: s.replayed_copy_bytes,
                soft_selected_bytes: s.soft_selected_bytes,
                soft_budget_unsatisfied: s.soft_budget_unsatisfied,
                hard_budget_blocked: s.hard_budget_blocked,
                upload_budget_blocked: s.upload_budget_blocked,
                conservative_full_sources: s.conservative_full_sources,
            };
    }
}
