//! 窄逐view借用出口与原owner保留；Single动态偏移保持空。
use super::*;
impl SceneRenderer {
    fn lighting_for_view(&self, slot: u32) -> &FamilyLightingBindings {
        let shadow = self.shadow_families.family_for_view(slot);
        self.lighting_bindings
            .as_ref()
            .expect("实际照明目录已装配")
            .families
            .iter()
            .find(|b| b.shadow == *shadow.view && b.shadow_lease.same_allocation(shadow.lease))
            .expect("实际视图的阴影族与照明绑定必须配对")
    }
    pub(in crate::canvas_wgpu::scene) fn lighting_bindings_for_view(
        &self,
        slot: u32,
    ) -> &wgpu::BindGroup {
        &self.lighting_for_view(slot).group
    }
    pub(in crate::canvas_wgpu::scene) fn lighting_dynamic_offsets_for_view(
        &self,
        slot: u32,
    ) -> &[u32] {
        &self.lighting_for_view(slot).dynamic_offsets
    }
    pub(in crate::canvas_wgpu::scene) fn retain_lighting_for_view(
        &self,
        slot: u32,
        uploads: &mut FrameUploads<'_>,
    ) {
        self.lighting_for_view(slot).retain_resources(uploads);
    }
    /// 旧单视图专项只借第一实际族；观察owner亦同步保留原票据。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_lighting_binding_resources(
        &self,
    ) -> (wgpu::BindGroup, Vec<ResourceLease>) {
        let bindings = self.lighting_for_view(0);
        let mut leases = vec![bindings.shadow_lease.clone()];
        if let Some(csm) = &bindings.csm {
            leases.push(csm.lease().clone());
        }
        if let Some(environment) = &bindings.environment {
            leases.extend([
                environment.diffuse.lease.clone(),
                environment.prefilter.lease.clone(),
                environment.dfg.lease.clone(),
                environment.params.lease.clone(),
            ]);
        }
        (bindings.group.clone(), leases)
    }
}
