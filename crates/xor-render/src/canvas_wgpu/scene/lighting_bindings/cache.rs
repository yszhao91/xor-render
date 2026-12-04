//! 实际配对BG缓存；先释放所有GPU强句柄，最后释放原资源票据。
use super::*;
pub(super) struct FamilyLightingBindings {
    pub(super) group: wgpu::BindGroup,
    pub(super) shadow: wgpu::TextureView,
    pub(super) environment: Option<EnvironmentBindingSnapshot>,
    pub(super) shadow_lease: ResourceLease,
    pub(super) csm: Option<ShadowUniformBindingSnapshot>,
    pub(super) dynamic_offsets: Vec<u32>,
    pub(super) view_offsets: Option<Box<[[u32; 2]; 16]>>,
    pub(super) effects: effects::LightingEffects,
}
impl FamilyLightingBindings {
    /// 顺序由布局binding7(CSM)/12(Local)确定；逐view本地行冷缓存，draw不分配Vec。
    pub(super) fn dynamic_offsets_for_view(&self, slot: u32) -> &[u32] {
        match &self.view_offsets {
            Some(offsets) => &offsets[slot as usize][..1 + usize::from(self.csm.is_some())],
            None => &self.dynamic_offsets,
        }
    }

    pub(super) fn matches(
        &self,
        shadow: &ShadowFamilyRef<'_>,
        environment: &Option<EnvironmentBindingSnapshot>,
        csm: &Option<ShadowUniformBindingSnapshot>,
    ) -> bool {
        self.shadow == *shadow.view
            && self.shadow_lease.same_allocation(shadow.lease)
            && match (&self.csm, csm) {
                (Some(a), Some(b)) => a.same_resources(b),
                (None, None) => true,
                _ => false,
            }
            && match (&self.environment, environment) {
                (Some(a), Some(b)) => a.same_resources(b),
                (None, None) => true,
                _ => false,
            }
    }
    pub(super) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.shadow_lease.clone());
        if let Some(csm) = &self.csm {
            csm.retain_read(uploads);
        }
        if let Some(environment) = &self.environment {
            environment.retain_resources(uploads);
        }
        self.effects.retain_resources(uploads);
    }
}
