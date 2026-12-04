//! 有界拓扑候选只派生自当前draw/source；原refit持续保证业务边界正确。
mod allocation;
mod builder;
mod commit;
mod diagnostics;
mod gpu;
#[cfg(test)]
mod observation;
mod planning;
mod step;
#[cfg(test)]
mod tests;
mod warmup;
use super::{HierarchyState, SpatialNode, SpatialTree, spatial};
use crate::canvas_wgpu::resource_budget::{AllocationIdentity, ResourceLease};
pub(in crate::canvas_wgpu) use planning::SpatialMaintenancePlan;

#[derive(Default)]
pub(in crate::canvas_wgpu::scene::visibility) struct MaintenanceState {
    pub(super) base: Option<AllocationIdentity>,
    pub(super) changed: u64,
    pub(super) initial_area: f64,
    job: Option<builder::BuildJob>,
}
/// 未完成初始化的节点w=0，真实叶级GPU仍筛原来源；不拿旧bounds认证新排列。
pub(super) struct Warmup {
    pub(super) cursor: usize,
    pub(super) leaves_done: bool,
}

fn area(tree: &SpatialTree) -> f64 {
    tree.roots
        .iter()
        .map(|&root| {
            let node = tree.nodes[root as usize];
            if node.minimum[3] == 0.0 {
                return 0.0;
            }
            let d: [f64; 3] = std::array::from_fn(|i| {
                (f64::from(node.maximum[i]) - f64::from(node.minimum[i])).max(0.0)
            });
            2.0 * (d[0] * d[1] + d[1] * d[2] + d[2] * d[0])
        })
        .sum()
}
