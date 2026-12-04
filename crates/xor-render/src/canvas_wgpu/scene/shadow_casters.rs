//! 独立方向阴影生产者；沿原可见性账号收费，不借相机LOD/M1输出。
mod bindings;
mod create;
mod execution;
mod layout;
mod local_program;
mod memory;
mod params;
mod plan;
mod program;
#[cfg(test)]
mod program_observation;
mod raster;
#[cfg(test)]
mod tests;
mod validation;

use super::visibility::{IndirectIndexMode, scan::ScanLayout};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::production::ShadowCasterGraphLayout;
use std::{cell::RefCell, sync::Arc};

pub(in crate::canvas_wgpu::scene) use params::ShadowCasterRouteInput;
pub(in crate::canvas_wgpu::scene) use plan::ShadowCasterPlan;
pub(in crate::canvas_wgpu::scene) use program::CasterProgram;

pub(in crate::canvas_wgpu::scene) struct GpuShadowCasters {
    buffers: [wgpu::Buffer; 7],
    program: Arc<CasterProgram>,
    draw_bindings: wgpu::BindGroup,
    scan: ScanLayout,
    stride: u64,
    candidates: u32,
    bins: u32,
    family_count: u32,
    cascade_count: u32,
    route_count: u32,
    mode: IndirectIndexMode,
    // BG缓存在真实Buffer身份变化时才替换，并保持全部输入原票据。
    input_cache: RefCell<Option<bindings::CasterBindings>>,
    graph: Arc<ShadowCasterGraphLayout>,
    // GPU句柄、BG和cache先销毁；最后实际owner结束才退款。
    leases: [ResourceLease; 7],
    budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
}

pub(super) const PARAMS: usize = 0;
pub(super) const CATALOG: usize = 1;
pub(super) const STAGES: usize = 2;
pub(super) const SCRATCH: usize = 3;
pub(super) const VISIBLE: usize = 4;
pub(super) const ARGS: usize = 5;
pub(super) const BASES: usize = 6;

impl GpuShadowCasters {
    pub(in crate::canvas_wgpu::scene) fn graph_layout(&self) -> &Arc<ShadowCasterGraphLayout> {
        &self.graph
    }

    pub(in crate::canvas_wgpu::scene) fn resource_leases(&self) -> Vec<ResourceLease> {
        self.leases.to_vec()
    }

    pub(in crate::canvas_wgpu::scene) fn capacity_bytes(&self) -> u64 {
        self.leases.iter().map(ResourceLease::bytes).sum()
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_resources(
        &self,
    ) -> Vec<(wgpu::Buffer, ResourceLease)> {
        self.buffers
            .iter()
            .cloned()
            .zip(self.leases.iter().cloned())
            .collect()
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_outputs(
        &self,
    ) -> (&wgpu::Buffer, &wgpu::Buffer, u32, u32) {
        (
            &self.buffers[ARGS],
            &self.buffers[VISIBLE],
            self.bins,
            self.candidates,
        )
    }

    /// 保留实际程序owner供合同比较Arc身份；不将wgpu局部ID当作设备身份。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_program(&self) -> Arc<CasterProgram> {
        Arc::clone(&self.program)
    }
}
