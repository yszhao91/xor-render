//! 两个局部Cube与共同304B环境块来自同一已提交版本；缺槽借原收费黑Cube。
use super::super::{
    binding::{EnvironmentBindingSnapshot, EnvironmentTextureBinding},
    state::EnvironmentState,
};
use crate::canvas_wgpu::uploads::FrameUploads;

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct ReflectionProbeBindingSnapshot {
    pub environment: EnvironmentBindingSnapshot,
    pub cubes: [EnvironmentTextureBinding; 2],
}
impl ReflectionProbeBindingSnapshot {
    pub(in crate::canvas_wgpu::scene) fn same_resources(&self, other: &Self) -> bool {
        self.environment.same_resources(&other.environment)
            && self
                .cubes
                .iter()
                .zip(&other.cubes)
                .all(|(a, b)| a.view == b.view && a.lease.same_allocation(&b.lease))
    }
    pub(in crate::canvas_wgpu::scene) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        self.environment.retain_resources(uploads);
        for cube in &self.cubes {
            uploads.retain_frame_resource(cube.lease.clone());
        }
    }
}
impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn reflection_probes_enabled(&self) -> bool {
        self.probes.packet.is_some()
    }
    /// pending槽只有真实黑Cube；Ready槽才借对应GGX Cube，DFG沿同一原预算共享。
    pub(in crate::canvas_wgpu::scene) fn reflection_probe_binding_snapshot(
        &self,
    ) -> Option<ReflectionProbeBindingSnapshot> {
        self.probes.packet.as_ref()?;
        let bank = self.bank.as_ref().expect("probe完整准入包含原环境bank");
        let mut environment = self.binding_snapshot().expect("probe早门已验证Full采样");
        if let Some(dfg) = self.dfg.as_ref().filter(|d| d.completion.is_ready()) {
            environment.dfg = dfg.binding.clone();
        }
        assert_eq!(
            environment.params.buffer.size(),
            304,
            "Probe参数与布局必须同版"
        );
        let cubes = std::array::from_fn(|slot| {
            self.probes.active[slot].as_ref().map_or_else(
                || bank.black.clone(),
                |active| active.version.prefilter.clone(),
            )
        });
        Some(ReflectionProbeBindingSnapshot { environment, cubes })
    }
}
