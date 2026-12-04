//! 仅非拥有测试观察；不克隆Texture/View，不延长任何强Arc寿命。
use super::owner::{FullscreenExecutionPlan, PreparedFullscreenProgram};
use crate::canvas_wgpu::{
    resource_budget::AllocationIdentity,
    scene::targets::{AttachmentRole, PendingTargetAllocations},
    WgpuCanvasRenderer,
};
use std::{
    any::Any,
    collections::HashMap,
    sync::{Arc, Weak},
};
type WeakOwner = Weak<dyn Any + Send + Sync>;
fn weak<T: Any + Send + Sync>(owner: &Arc<T>) -> WeakOwner {
    let w: Weak<T> = Arc::downgrade(owner);
    w
}
pub(in crate::canvas_wgpu::compute) struct PlanProbe {
    pub execution: WeakOwner,
    pub targets: Vec<AllocationIdentity>,
    pub buffers: Vec<AllocationIdentity>,
}
pub(in crate::canvas_wgpu::compute) fn plan(plan: &FullscreenExecutionPlan) -> PlanProbe {
    PlanProbe {
        execution: weak(&plan.owner),
        targets: plan
            .owner
            .targets
            .iter()
            .map(|t| t.lease().allocation_identity())
            .collect(),
        buffers: plan
            .owner
            .buffers
            .iter()
            .map(|b| b.lease.allocation_identity())
            .collect(),
    }
}
pub(in crate::canvas_wgpu::compute) fn programs(
    programs: &[PreparedFullscreenProgram],
) -> Vec<WeakOwner> {
    programs.iter().map(|p| weak(&p.owner)).collect()
}
pub(in crate::canvas_wgpu::compute) struct PendingProbe {
    pub owners: Vec<WeakOwner>,
    pub live_at_capture: bool,
}
pub(in crate::canvas_wgpu::compute) fn pending(pending: &PendingTargetAllocations) -> PendingProbe {
    let owners = (0..64)
        .filter_map(|i| pending.get(AttachmentRole::Author(i)))
        .map(weak)
        .collect::<Vec<_>>();
    let live_at_capture = !owners.is_empty() && owners.iter().all(|w| w.strong_count() > 0);
    PendingProbe {
        owners,
        live_at_capture,
    }
}
pub(in crate::canvas_wgpu::compute) fn pool(renderer: &WgpuCanvasRenderer) -> [u64; 7] {
    let p = renderer.scene.test_author_target_pool_snapshot();
    [
        u64::from(p.cached_textures),
        u64::from(p.idle_textures),
        p.cached_bytes,
        p.idle_bytes,
        p.created_textures,
        p.reused_textures,
        p.evicted_textures,
    ]
}
/// 真身份仅在Owner仍活时作Eq；日志仅输出该scope内关系标签，不序列化/缓存真实身份。
pub(in crate::canvas_wgpu::compute) fn relations(
    probes: &[&PlanProbe],
    targets: bool,
) -> Vec<Vec<u32>> {
    let mut ids = HashMap::new();
    let mut next = 0;
    probes
        .iter()
        .map(|p| {
            let rows = if targets { &p.targets } else { &p.buffers };
            rows.iter()
                .map(|id| {
                    *ids.entry(*id).or_insert_with(|| {
                        let n = next;
                        next += 1;
                        n
                    })
                })
                .collect()
        })
        .collect()
}
