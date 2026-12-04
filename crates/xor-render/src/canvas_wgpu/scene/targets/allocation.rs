//! 只消费已准入的真实allocation；Texture池复用不能改变逻辑附件内容合同。
use super::{
    AdmittedTargetAllocations, AttachmentPool, AttachmentRole, AuxiliaryTargets, FrameTargetLayout,
    FrameTargets,
};

impl FrameTargets {
    pub(in crate::canvas_wgpu) fn from_admitted(
        device: &wgpu::Device,
        layout: FrameTargetLayout,
        admitted: AdmittedTargetAllocations,
        pool: &mut AttachmentPool,
    ) -> Self {
        let allocated = admitted.create(device, pool);
        let get = |role| {
            allocated
                .iter()
                .find(|(kind, _)| *kind == role)
                .map(|(_, owner)| owner)
        };
        let hdr = get(AttachmentRole::Hdr)
            .expect("HDR实际owner")
            .view()
            .clone();
        let depth = get(AttachmentRole::Depth)
            .expect("Depth实际owner")
            .view()
            .clone();
        let bloom_a = get(AttachmentRole::BloomA)
            .expect("Bloom实际owner")
            .view()
            .clone();
        let bloom_b = get(AttachmentRole::BloomB)
            .map_or_else(|| bloom_a.clone(), |owner| owner.view().clone());
        let perceptual = get(AttachmentRole::Perceptual).map(|owner| owner.view().clone());
        let hdr_msaa = get(AttachmentRole::HdrMsaa).map(|owner| owner.view().clone());
        let auxiliary = AuxiliaryTargets::from_allocations(layout, &allocated);
        let leases = allocated
            .iter()
            .map(|(_, owner)| owner.lease().clone())
            .collect();
        let reactive = super::reactive::ReactiveTargets::from_allocations(layout, &allocated);
        let screen_ao = super::screen_ao::ScreenAoTargets::from_allocations(layout, &allocated);
        let owners = allocated;
        Self {
            hdr,
            hdr_msaa,
            depth,
            bloom_a,
            bloom_b,
            perceptual,
            _owners: owners,
            leases,
            auxiliary,
            reactive,
            screen_ao,
            width: layout.width,
            height: layout.height,
            bloom_enabled: layout.bloom_enabled,
            spatial_aa_bytes: layout.spatial_aa_bytes,
            scene_sample_count: layout.scene_sample_count,
            msaa_color_bytes: layout.msaa_color_bytes,
            depth_bytes: layout.depth_bytes,
        }
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        layout: FrameTargetLayout,
        reservation: crate::canvas_wgpu::resource_budget::ResourceReservation,
    ) -> Self {
        let admitted = AdmittedTargetAllocations::from_reservation(layout, reservation);
        Self::from_admitted(device, layout, admitted, &mut AttachmentPool::default())
    }
}
