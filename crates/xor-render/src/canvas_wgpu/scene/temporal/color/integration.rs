//! 私有颜色绑定及真实resolve完成标记；不添加第二历史manager或participant。
use super::super::snapshot::PendingFrame;
use super::TemporalColorBindingsSnapshot;
use crate::canvas_wgpu::scene::SceneRenderer;
use std::sync::atomic::Ordering;

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn temporal_color_bindings(
        &self,
    ) -> Option<&TemporalColorBindingsSnapshot> {
        let PendingFrame::Motion(frame) = self.temporal.pending.as_ref()? else {
            return None;
        };
        Some(&frame.color.as_ref()?.bindings)
    }
    /// 仅在真实TAA draw已编码后调用；尾Capture和prepare共同检查，不能漏Pass仍发布空颜色。
    pub(in crate::canvas_wgpu::scene) fn mark_temporal_color_resolved(&self) {
        let Some(PendingFrame::Motion(frame)) = self.temporal.pending.as_ref() else {
            panic!("TAA必须有同帧候选");
        };
        let color = frame.color.as_ref().expect("已获准颜色history");
        assert!(
            !color.resolved.swap(true, Ordering::AcqRel),
            "每候选TAA resolve只编码一次"
        );
    }
}
