//! 完整帧灯计划与恢复种子凭证；计划Drop只退款尚未消费的未来分配。
use super::super::{
    light_clusters::{ClusterPlan, DepthParams, ValidatedClusterParams},
    light_tables::LightTablePlan,
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceLease, ResourceReservation},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum LightPlanningBase {
    Current { refresh: bool },
    AuthoritativeRebuild,
}

impl LightPlanningBase {
    pub(super) fn rebuilding(self) -> bool {
        self == Self::AuthoritativeRebuild
    }

    pub(super) fn table_capacity(self, current: u64) -> u64 {
        if self.rebuilding() { 64 } else { current }
    }

    /// 种子与最终扩容表是两个实际分配；最终仍64B时只收一次种子费用。
    pub(super) fn allocation_bytes(
        self,
        current: u64,
        table: Option<&LightTablePlan>,
    ) -> Result<u64, CanvasRenderError> {
        let new_table = table.filter(|p| p.capacity != self.table_capacity(current));
        super::plan::checked_capacity(
            if self.rebuilding() { 64 } else { 0 },
            new_table.map_or(0, |p| p.capacity),
        )
    }
}

pub(in crate::canvas_wgpu) struct LightFramePlan {
    pub(super) table: Option<LightTablePlan>,
    pub(super) views: Vec<ClusterPlan>,
    pub(super) params: Vec<ValidatedClusterParams>,
    pub(super) depths: Vec<Option<DepthParams>>,
    pub(super) worst_case_writes: u64,
    pub(super) reused_views: Vec<bool>,
    pub(super) reservation: ResourceReservation,
    pub(super) recovery_seed_pending: bool,
    pub staging_bytes: u64,
    pub(super) allocations: Option<super::allocations::LightFrameAllocations>,
    pub(super) graph: std::sync::Arc<crate::production::LocalLightDirectoryGraphLayout>,
}

impl LightFramePlan {
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        self.graph.has_directory()
    }
    pub(in crate::canvas_wgpu) fn graph_layout(
        &self,
    ) -> &std::sync::Arc<crate::production::LocalLightDirectoryGraphLayout> {
        &self.graph
    }

    /// 仅权威恢复消费一次种子；root在所有准入成功后交给reset_resources_admitted。
    pub(in crate::canvas_wgpu) fn take_recovery_seed(&mut self) -> ResourceLease {
        assert!(
            std::mem::take(&mut self.recovery_seed_pending),
            "恢复种子只能消费一次"
        );
        if let Some(allocations) = &mut self.allocations {
            return allocations.seed.take().expect("恢复种子预付票据只消费一次");
        }
        self.reservation
            .lease(64)
            .expect("恢复种子已与灯资源一次准入")
    }
}

#[cfg(test)]
mod tests;
