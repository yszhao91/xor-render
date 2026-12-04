//! 实际获准设备能力决定 GPU Scene 或直接属性。两条路径共享快照语义。
mod accessors;
pub(in crate::canvas_wgpu::scene) mod budget;
#[cfg(feature = "gpu-diagnostics")]
mod diagnostics;
mod memory;
mod resource_leases;
pub(in crate::canvas_wgpu) use budget::validate_seed_budget;
mod commit;
mod construction;
mod delta_plan;
mod initial_plan;
mod planning;
pub(in crate::canvas_wgpu::scene) use delta_plan::InstanceUploadPlan;

use super::gpu_scene::{BudgetedGpuScenePlan, GpuSceneTables};

pub(super) enum InstanceBuffers {
    Attributes {
        buffer: wgpu::Buffer,
        capacity: u64,
        used: u64,
        lease: crate::canvas_wgpu::resource_budget::ResourceLease,
        budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
    },
    SceneTables(Box<GpuSceneTables>),
}

pub(super) enum InstanceBufferPlan {
    Attributes(budget::AttributeBufferPlan),
    SceneTables(Box<BudgetedGpuScenePlan>),
}
