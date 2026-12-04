//! 未来逐来源边界只借原Delta的有序写；不为HLOD再扫描整Scene。
use super::{BoundsChanges, SceneAabb, SceneBounds};
impl SceneBounds {
    pub(in crate::canvas_wgpu::scene) fn hlod_world_at(
        &self,
        index: usize,
        changes: Option<&BoundsChanges>,
    ) -> Option<SceneAabb> {
        changes
            .and_then(|c| {
                c.writes
                    .binary_search_by_key(&index, |w| w.0)
                    .ok()
                    .map(|i| c.writes[i].2)
            })
            .unwrap_or_else(|| self.world_at(index))
    }
}
