//! 可借同帧附件；缓存与编码必须保留每个实际texture原租约。
use super::{AttachmentAllocation, AttachmentRole, FrameTargetLayout, FrameTargets};
use std::sync::Arc;
pub(super) struct ScreenAoTargets {
    raw: Arc<AttachmentAllocation>,
    filtered: Arc<AttachmentAllocation>,
}
impl ScreenAoTargets {
    pub(super) fn from_allocations(
        layout: FrameTargetLayout,
        allocated: &[(AttachmentRole, Arc<AttachmentAllocation>)],
    ) -> Option<Self> {
        if !layout.screen_ao {
            return None;
        }
        let get = |role| {
            allocated
                .iter()
                .find(|(r, _)| *r == role)
                .unwrap()
                .1
                .clone()
        };
        Some(Self {
            raw: get(AttachmentRole::ScreenAoRaw),
            filtered: get(AttachmentRole::ScreenAoFiltered),
        })
    }
}
impl FrameTargets {
    pub(in crate::canvas_wgpu) fn screen_ao_enabled(&self) -> bool {
        self.screen_ao.is_some()
    }
    pub(in crate::canvas_wgpu) fn screen_ao_allocation(
        &self,
        role: AttachmentRole,
    ) -> Option<&AttachmentAllocation> {
        let owners = self.screen_ao.as_ref()?;
        match role {
            AttachmentRole::ScreenAoRaw => Some(&owners.raw),
            AttachmentRole::ScreenAoFiltered => Some(&owners.filtered),
            _ => None,
        }
    }
}
