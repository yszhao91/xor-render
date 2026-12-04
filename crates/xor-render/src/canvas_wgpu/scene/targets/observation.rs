//! 非拥有弱身份仅供实际池合同；观察者不能改变退役条件或绕过配对票据。
use super::{AttachmentAllocation, FrameTargets};
use std::sync::{Arc, Weak};

impl FrameTargets {
    pub(in crate::canvas_wgpu::scene) fn test_hdr_owner(&self) -> Weak<AttachmentAllocation> {
        let owner = self
            ._owners
            .iter()
            .find(|(_, owner)| owner.texture() == self.hdr.texture())
            .expect("HDR view必须来自同版实际owner");
        Arc::downgrade(&owner.1)
    }
}
