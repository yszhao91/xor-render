//! 世界坐标域退休时排空所有视图，完整交付已挂起和当前预览的取消。
use super::*;

impl ViewInteractions {
    pub(in crate::canvas_wgpu) fn take_coordinate_cancellations(
        &mut self,
    ) -> Vec<(String, CanvasInputOutcome)> {
        let mut entries = std::mem::take(&mut self.entries)
            .into_iter()
            .collect::<Vec<_>>();
        // 最多16个冷视图，固定交付顺序不依赖 HashMap 随机布局。
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        entries
            .into_iter()
            .filter_map(|(id, mut entry)| {
                let mut outcome = entry.interaction.cancel();
                outcome
                    .gizmo_interactions
                    .splice(0..0, entry.pending_cancel.gizmo_interactions);
                outcome
                    .object_drag_interactions
                    .splice(0..0, entry.pending_cancel.object_drag_interactions);
                (outcome != CanvasInputOutcome::default()).then_some((id, outcome))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
