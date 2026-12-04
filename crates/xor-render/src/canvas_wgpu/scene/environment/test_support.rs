//! 仅测试观察真实生产输出；每个句柄必须与同allocation票据一起克隆。
use super::{
    binding::{EnvironmentBindingSnapshot, EnvironmentBufferBinding, EnvironmentTextureBinding},
    dispatch::DiffuseDispatch,
    layout::{DFG_SIZE, DIFFUSE_SIZE, PREFILTER_MIPS, PREFILTER_SIZE},
    state::EnvironmentState,
};
use crate::{
    canvas_scene::EnvironmentMode,
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
};

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct EnvironmentTestOutputs {
    pub diffuse: EnvironmentTextureBinding,
    pub prefilter: EnvironmentTextureBinding,
    pub dfg: EnvironmentTextureBinding,
    pub params: EnvironmentBufferBinding,
    pub panorama: Option<EnvironmentTextureBinding>,
    pub source_cube: Option<EnvironmentTextureBinding>,
    pub projection_radiance: Option<EnvironmentTextureBinding>,
    pub projection_directions: Option<EnvironmentTextureBinding>,
    pub source_extent: [u32; 2],
    pub source_cube_size: u32,
    pub source_mip_count: u32,
    pub prefilter_size: u32,
    pub prefilter_mip_count: u32,
    pub diffuse_size: u32,
    pub dfg_size: u32,
}

impl EnvironmentState {
    /// 测试选择仅允许无GPU资源/预留的fresh状态，成功一次后整个生命周期固定。
    pub(in crate::canvas_wgpu::scene) fn test_force_diffuse_workgroup_lanes(
        &mut self,
        lanes: u32,
    ) -> Result<(), CanvasRenderError> {
        if self.diffuse_force_locked
            || self.bank.is_some()
            || self.hdr.is_some()
            || self.stream.candidate.is_some()
            || self.dfg.is_some()
            || self.pipelines.is_some()
            || self.scheduled_cook.is_some()
            || self.version_id != 0
            || self.next_version != 1
            || self.budget.used_bytes() != 0
        {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "漫反射测试变体只能在无资源和预留的fresh状态设置一次",
            });
        }
        let dispatch = match lanes {
            1 => DiffuseDispatch::SerialPixels,
            64 => DiffuseDispatch::Workgroup64,
            _ => {
                return Err(CanvasRenderError::InvalidEnvironment {
                    reason: "漫反射测试变体的每输出lane数只能是1或64",
                });
            }
        };
        dispatch.validate(&self.capabilities)?;
        self.diffuse_dispatch = dispatch;
        self.diffuse_force_locked = true;
        Ok(())
    }

    pub(in crate::canvas_wgpu) fn test_outputs(&self) -> Option<EnvironmentTestOutputs> {
        self.hdr.as_ref().map(outputs_for)
    }

    /// 仅测试观察尚未可见的完整候选，每个实际句柄仍与同allocation Lease配对。
    pub(in crate::canvas_wgpu) fn test_candidate_outputs(&self) -> Option<EnvironmentTestOutputs> {
        self.stream
            .candidate
            .as_ref()
            .map(|candidate| outputs_for(&candidate.current))
    }

    /// 克隆实际末批BG及同角色Lease；观察者不能变成未计费raw句柄owner。
    pub(in crate::canvas_wgpu) fn test_scheduled_cook_resources(
        &self,
    ) -> Option<(
        Vec<wgpu::BindGroup>,
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    )> {
        let range = self.scheduled_range.as_ref()?;
        let scratch = self.scheduled_cook.as_ref()?;
        let bindings = scratch.bound_recipes[range.start..range.end]
            .iter()
            .map(|bound| bound.bind_group.clone())
            .collect();
        let leases = self
            .accessed_cook_leases(scratch)
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        Some((bindings, leases))
    }

    pub(in crate::canvas_wgpu) fn test_bank(&self) -> Option<EnvironmentBindingSnapshot> {
        self.bank.as_ref().map(|bank| EnvironmentBindingSnapshot {
            diffuse: bank.black.clone(),
            prefilter: bank.black.clone(),
            dfg: bank.zero_dfg.clone(),
            params: bank.params.clone(),
            sampler: bank.sampler.clone(),
            version_id: 0,
            mode: EnvironmentMode::Preview,
        })
    }

    /// 账本观察者没有GPU句柄或资源票据，不会妨碍最后owner退款。
    pub(in crate::canvas_wgpu) fn test_budget(&self) -> ResourceBudget {
        self.budget.clone()
    }
}

fn outputs_for(current: &super::cache::HdrCurrent) -> EnvironmentTestOutputs {
    let version = &current.version;
    EnvironmentTestOutputs {
        diffuse: version.diffuse.clone(),
        prefilter: version.prefilter.clone(),
        dfg: version.dfg.binding.clone(),
        params: version.params.clone(),
        panorama: current
            .scratch
            .as_ref()
            .map(|scratch| scratch.panorama.clone()),
        source_cube: Some(version.source_cube.clone()),
        projection_radiance: current
            .scratch
            .as_ref()
            .map(|scratch| scratch.projection_radiance.clone()),
        projection_directions: current
            .scratch
            .as_ref()
            .map(|scratch| scratch.projection_directions.clone()),
        source_extent: version.layout.source_extent,
        source_cube_size: version.layout.source_cube_size,
        source_mip_count: version.layout.source_mip_count,
        prefilter_size: PREFILTER_SIZE,
        prefilter_mip_count: PREFILTER_MIPS,
        diffuse_size: DIFFUSE_SIZE,
        dfg_size: DFG_SIZE,
    }
}
