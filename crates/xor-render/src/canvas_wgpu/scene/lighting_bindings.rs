//! 逐真实阴影族group2目录；view重排不改变实际资源，环境版本变更共同重绑。
mod access;
mod cache;
mod creation;
mod drawing;
mod effects;
use super::{
    SceneRenderer, environment::EnvironmentBindingSnapshot,
    shadow_cascades::uniforms::ShadowUniformBindingSnapshot, shadow_families::ShadowFamilyRef,
};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use cache::FamilyLightingBindings;
pub(super) struct LightingBindings {
    families: Vec<FamilyLightingBindings>,
    extended: Vec<FamilyLightingBindings>,
}
impl SceneRenderer {
    /// 所有描述/票据已获准并commit；这里不做晚到的预算分配。
    pub(in crate::canvas_wgpu) fn ensure_lighting_bindings(
        &mut self,
        device: &wgpu::Device,
    ) -> u32 {
        let environment = self.environment.binding_snapshot();
        if self.lighting_bindings.as_ref().is_some_and(|bindings| {
            bindings.families.len() == self.shadow_families.resource_count() as usize
                && self.shadow_families.families().all(|shadow| {
                    bindings.families.iter().any(|binding| {
                        binding.matches(
                            &shadow,
                            &environment,
                            &self
                                .shadow_families
                                .csm_uniform_ref(shadow.family_slot)
                                .map(|u| u.snapshot()),
                        )
                    })
                })
        }) {
            return 0;
        }
        let (mut old, extended) = self
            .lighting_bindings
            .take()
            .map_or_else(|| (Vec::new(), Vec::new()), |b| (b.families, b.extended));
        let mut created = 0;
        let families = self
            .shadow_families
            .families()
            .map(|shadow| {
                let csm = self
                    .shadow_families
                    .csm_uniform_ref(shadow.family_slot)
                    .map(|u| u.snapshot());
                if let Some(index) = old
                    .iter()
                    .position(|b| b.matches(&shadow, &environment, &csm))
                {
                    return old.remove(index);
                }
                created += 1;
                creation::create(
                    device,
                    &self.pipelines.lighting_layout,
                    &self.shadow_sampler,
                    shadow,
                    environment.clone(),
                    csm,
                )
            })
            .collect();
        self.lighting_bindings = Some(LightingBindings { families, extended });
        created
    }
}
