//! Reactive覆写普通帧附件；历史candidate永不进入此池。
use super::{AttachmentAllocation, AttachmentRole, FrameTargetLayout, FrameTargets};
use std::sync::Arc;

/// 同主图深度sample_count的源；4×由显式max解析保留任何样本的响应。
pub(in crate::canvas_wgpu) struct ReactiveViews<'a> {
    pub source: &'a wgpu::TextureView,
    pub resolved: Option<&'a wgpu::TextureView>,
    pub sample_count: u32,
}
pub(super) struct ReactiveTargets {
    source: Arc<AttachmentAllocation>,
    resolved: Arc<AttachmentAllocation>,
    samples: u32,
}
impl ReactiveTargets {
    pub(super) fn from_allocations(
        layout: FrameTargetLayout,
        allocations: &[(AttachmentRole, Arc<AttachmentAllocation>)],
    ) -> Option<Self> {
        if !layout.temporal_aa {
            return None;
        }
        let get = |role| {
            allocations
                .iter()
                .find(|(r, _)| *r == role)
                .map(|(_, o)| o.clone())
        };
        let resolved = get(AttachmentRole::Reactive).expect("TAA获准计划有真实Reactive");
        let source = get(AttachmentRole::ReactiveSource).unwrap_or_else(|| resolved.clone());
        Some(Self {
            source,
            resolved,
            samples: layout.scene_sample_count,
        })
    }
}
impl FrameTargets {
    /// 原已收费owner唯一借用出口；Surface/时域只读借用，Post可显式clone同Arc保租约。
    pub(in crate::canvas_wgpu) fn allocation(
        &self,
        role: AttachmentRole,
    ) -> Option<&Arc<AttachmentAllocation>> {
        self._owners
            .iter()
            .find(|(r, _)| *r == role)
            .map(|(_, owner)| owner)
    }
    pub(in crate::canvas_wgpu) fn reactive_views(&self) -> Option<ReactiveViews<'_>> {
        self.reactive.as_ref().map(|r| ReactiveViews {
            source: r.source.view(),
            resolved: (r.samples > 1).then(|| r.resolved.view()),
            sample_count: r.samples,
        })
    }
    pub(in crate::canvas_wgpu) fn reactive_view(&self) -> Option<&wgpu::TextureView> {
        self.reactive.as_ref().map(|r| r.resolved.view())
    }
    pub(in crate::canvas_wgpu) fn reactive_texture(&self) -> Option<&wgpu::Texture> {
        self.reactive.as_ref().map(|r| r.resolved.texture())
    }
}
