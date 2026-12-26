//! 有限逐阴影族×实际effect布局目录；无AO资源的CAD-only不用AO族。
use super::*;
use crate::canvas_wgpu::scene::{
    environment::ReflectionProbeBindingSnapshot, environment::SheenEnvironmentBindingSnapshot,
    local_shadows::LocalShadowLightingSnapshot, screen_ao::ScreenAoLightingSnapshot,
};
#[derive(Clone, Default)]
pub(super) struct LightingEffects {
    pub mode: u8,
    pub probes: Option<ReflectionProbeBindingSnapshot>,
    pub sheen: Option<SheenEnvironmentBindingSnapshot>,
    pub ao: Option<ScreenAoLightingSnapshot>,
    pub local_shadows: Option<LocalShadowLightingSnapshot>,
}
impl LightingEffects {
    fn same_resources(&self, other: &Self) -> bool {
        self.mode == other.mode
            && match (&self.probes, &other.probes) {
                (Some(a), Some(b)) => a.same_resources(b),
                (None, None) => true,
                _ => false,
            }
            && match (&self.local_shadows, &other.local_shadows) {
                (Some(a), Some(b)) => a.same_resources(b),
                (None, None) => true,
                _ => false,
            }
            && match (&self.sheen, &other.sheen) {
                (Some(a), Some(b)) => a.same_resources(b),
                (None, None) => true,
                _ => false,
            }
            && match (&self.ao, &other.ao) {
                (Some(a), Some(b)) => a.same_resources(b),
                (None, None) => true,
                _ => false,
            }
    }
    pub(super) fn retain_resources(&self, u: &mut FrameUploads<'_>) {
        if let Some(p) = &self.probes {
            p.retain_resources(u);
        }
        if let Some(s) = &self.local_shadows {
            s.retain_resources(u);
        }
        if let Some(s) = &self.sheen {
            s.retain_resources(u);
        }
        if let Some(a) = &self.ao {
            a.retain_resources(u);
        }
    }
}
impl SceneRenderer {
    /// Environment与AO真实owner已commit和装配后调用，不创建额外中性资源。
    pub(in crate::canvas_wgpu::scene) fn ensure_main_layer_lighting(
        &mut self,
        device: &wgpu::Device,
    ) -> u32 {
        let environment = self.environment.binding_snapshot();
        let probes = self.environment.reflection_probe_binding_snapshot();
        let sheen = self.environment.sheen_binding_snapshot();
        let ao = self.screen_ao_lighting_snapshot();
        let mut solar_ao = ao.clone();
        if let Some(a) = solar_ao.as_mut() {
            a.memo = self
                .targets
                .as_ref()
                .and_then(|t| t.auxiliary.as_ref()?.memo())
                .map(|list| list.map(|(v, l)| (v.clone(), l.clone())));
        }
        if let (Some(a), Some(color)) = (
            solar_ao.as_mut(),
            self.temporal_color_bindings().filter(|b| {
                b.clouds && super::super::cloud_volume::solar_supported(&device.limits())
            }),
        ) {
            a.solar = Some((
                color.candidate_color().1.clone(),
                color.candidate_color_source().1.clone(),
            ));
        }
        let local_shadows = self.local_shadow_lighting_snapshot();
        let Some(bindings) = self.lighting_bindings.as_mut() else {
            return 0;
        };
        let mut old = std::mem::take(&mut bindings.extended);
        let mut result = Vec::new();
        let mut created = 0;
        for mode in 1..16u8 {
            let Some(layout) = self.pipelines.main_layer_lighting_layout(mode) else {
                continue;
            };
            if mode & 8 != 0 && probes.is_none() {
                continue;
            }
            let environment = if mode & 8 != 0 {
                probes.as_ref().map(|p| p.environment.clone())
            } else {
                environment.clone()
            };
            if mode & 2 != 0 && ao.is_none() {
                continue;
            }
            if mode & 4 != 0 && local_shadows.is_none() {
                continue;
            }
            let effects = LightingEffects {
                mode,
                probes: if mode & 8 != 0 { probes.clone() } else { None },
                local_shadows: if mode & 4 != 0 {
                    local_shadows.clone()
                } else {
                    None
                },
                sheen: if mode & 1 != 0 { sheen.clone() } else { None },
                ao: if mode == 2 {
                    solar_ao.clone()
                } else if mode & 2 != 0 {
                    ao.clone()
                } else {
                    None
                },
            };
            for shadow in self.shadow_families.families() {
                let csm = self
                    .shadow_families
                    .csm_uniform_ref(shadow.family_slot)
                    .map(|u| u.snapshot());
                if let Some(i) = old.iter().position(|b| {
                    b.matches(&shadow, &environment, &csm) && b.effects.same_resources(&effects)
                }) {
                    result.push(old.swap_remove(i));
                    continue;
                }
                result.push(creation::create_with_effects(
                    device,
                    layout,
                    &self.shadow_sampler,
                    shadow,
                    environment.clone(),
                    csm,
                    effects.clone(),
                ));
                created += 1;
            }
        }
        bindings.extended = result;
        created
    }
    pub(in crate::canvas_wgpu::scene) fn main_layer_lighting_for_view(
        &self,
        slot: u32,
        mode: u8,
    ) -> (&wgpu::BindGroup, &[u32]) {
        if mode == 0 {
            return (
                self.lighting_bindings_for_view(slot),
                self.lighting_dynamic_offsets_for_view(slot),
            );
        }
        let shadow = self.shadow_families.family_for_view(slot);
        let b = self
            .lighting_bindings
            .as_ref()
            .expect("实际照明目录")
            .extended
            .iter()
            .find(|b| {
                b.effects.mode == mode
                    && b.shadow == *shadow.view
                    && b.shadow_lease.same_allocation(shadow.lease)
            })
            .expect("实际view扩展族已整体装配");
        (&b.group, b.dynamic_offsets_for_view(slot))
    }
    pub(in crate::canvas_wgpu::scene) fn retain_main_layer_lighting(
        &self,
        slot: u32,
        mode: u8,
        u: &mut FrameUploads<'_>,
    ) {
        if mode == 0 {
            self.retain_lighting_for_view(slot, u);
            return;
        }
        let shadow = self.shadow_families.family_for_view(slot);
        self.lighting_bindings
            .as_ref()
            .unwrap()
            .extended
            .iter()
            .find(|b| {
                b.effects.mode == mode
                    && b.shadow == *shadow.view
                    && b.shadow_lease.same_allocation(shadow.lease)
            })
            .expect("实际扩展照明owner")
            .retain_resources(u);
    }
}
