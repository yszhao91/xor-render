//! 诊断只读缓存事实；不扫描磁盘、不轮询设备、不把编码/排队冒充完成。
use super::*;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub(in crate::canvas_wgpu) struct TextureStreamingStats {
    pub(in crate::canvas_wgpu) queued_sources: u32,
    pub(in crate::canvas_wgpu) pending_candidates: u32,
    pub(in crate::canvas_wgpu) ready_candidates: u32,
    pub(in crate::canvas_wgpu) candidate_bytes: u64,
    pub(in crate::canvas_wgpu) new_padded_copy_bytes: u64,
    pub(in crate::canvas_wgpu) replayed_copy_bytes: u64,
    pub(in crate::canvas_wgpu) soft_selected_bytes: u64,
    pub(in crate::canvas_wgpu) soft_budget_unsatisfied: bool,
    pub(in crate::canvas_wgpu) hard_budget_blocked: bool,
    pub(in crate::canvas_wgpu) upload_budget_blocked: bool,
    pub(in crate::canvas_wgpu) conservative_full_sources: u32,
}
impl StreamingState {
    pub(in crate::canvas_wgpu::scene::textures) fn install_sources(
        &mut self,
        sources: SourceDirectory,
    ) {
        self.candidates.retain(|key, c| {
            sources
                .get(key)
                .is_some_and(|s| Arc::ptr_eq(s, &c.owner.source))
        });
        self.active_sources
            .retain(|key, _| sources.contains_key(key));
        self.stability.retain(|key, _| sources.contains_key(key));
        if self.sources.len() != sources.len()
            || self
                .sources
                .iter()
                .any(|(key, old)| !sources.get(key).is_some_and(|new| Arc::ptr_eq(old, new)))
        {
            self.geometry = None;
        }
        self.sources = sources;
        self.stats.queued_sources = self
            .sources
            .iter()
            .filter(|(key, source)| {
                !self
                    .active_sources
                    .get(*key)
                    .is_some_and(|active| Arc::ptr_eq(active, source))
            })
            .count() as u32;
    }
}
impl super::super::TextureCache {
    pub(in crate::canvas_wgpu::scene) fn streaming_promotion_ready(&self) -> bool {
        self.streaming.candidates.values().any(Candidate::ready)
    }
    pub(in crate::canvas_wgpu::scene) fn streaming_stats(&self) -> TextureStreamingStats {
        self.streaming.stats
    }
    pub(in crate::canvas_wgpu::scene) fn streaming_pending(&self) -> bool {
        self.streaming.stats.queued_sources != 0 || !self.streaming.candidates.is_empty()
    }
}
