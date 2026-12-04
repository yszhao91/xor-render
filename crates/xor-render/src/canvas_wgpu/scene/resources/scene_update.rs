//! 整帧前置场景更新计划；四条路线共享一次准入，无大规模稳定帧扫描。
mod author_programs;
mod bounds_view;
mod commit;
mod control_graph;
mod glass_view;
mod hlod;
mod native_view;
mod plan;
mod sheen_view;
mod skinning;
mod spatial_view;
#[cfg(test)]
mod tests;
mod view;
mod view_surface_layers;

use super::scene_upload::SceneResourcePlan;
use crate::canvas_wgpu::scene::instance_updates::{DeltaInstancePlan, FullInstancePlan};
use std::collections::HashSet;

/// 外层沿已有脏标记选择，不能因 M1 需要布局而强制 Delta 完整重建。
pub(in crate::canvas_wgpu) enum SceneUpdateRequest<'a> {
    Clean,
    Full,
    Delta(&'a HashSet<usize>),
}

/// 单次计划的未来实际 Buffer 描述容量；不含 used 行或另一个预算域。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct PlannedSceneCapacityView {
    pub(in crate::canvas_wgpu) transforms: u64,
    pub(in crate::canvas_wgpu) appearances: u64,
    pub(in crate::canvas_wgpu) references: u64,
    pub(in crate::canvas_wgpu) metadata: u64,
    pub(in crate::canvas_wgpu) materials: u64,
    pub(in crate::canvas_wgpu) vertices: u64,
    pub(in crate::canvas_wgpu) indices: u64,
    pub(in crate::canvas_wgpu) bounds: u64,
    /// 对象槽位、物理来源绘制项、边界行；均从真实表/纯计划O(1)读取。
    pub(in crate::canvas_wgpu) lod_rows: [u64; 3],
}

enum UpdateKind {
    Clean,
    Full(Box<SceneResourcePlan>),
    FullInstances(Box<FullInstancePlan>),
    Delta(Box<DeltaInstancePlan>),
}

/// 私有路线拥有 CPU 预检结果；只能在同一渲染器联合准入后消费一次。
pub(in crate::canvas_wgpu) struct SceneUpdatePlan {
    normal_updates: Option<super::super::terrain::surface_normals::NormalPlan>,
    kind: UpdateKind,
    planning_cpu_ns: u64,
    residency_bindings: Option<super::super::materials::MaterialBindingPlan>,
}

impl SceneUpdatePlan {
    /// 所有预算/暂存成功后、replay 或任何业务 mutation 前最后取号。
    /// 普通已绑定 Full 和两种实例快路径不另分配 scope。
    pub(in crate::canvas_wgpu) fn admit_identity_scope(
        &mut self,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        match &mut self.kind {
            UpdateKind::Full(plan) => plan.admit_identity_scope(),
            _ => Ok(()),
        }
    }

    /// 资产路径复用已装配完整计划；其前置耗时仍由资产调用方观察。
    pub(in crate::canvas_wgpu) fn from_full(plan: SceneResourcePlan) -> Self {
        Self {
            normal_updates: None,
            kind: UpdateKind::Full(Box::new(plan)),
            planning_cpu_ns: 0,
            residency_bindings: None,
        }
    }

    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        match &self.kind {
            UpdateKind::Clean => 0,
            UpdateKind::Full(plan) => plan.staging_bytes,
            UpdateKind::FullInstances(plan) => plan.staging_bytes,
            UpdateKind::Delta(plan) => plan.staging_bytes,
        }
    }

    /// 原 Delta Scatter 优化仍在联合准入后准备，失败时沿原 Copy 降级合同。
    pub(in crate::canvas_wgpu) fn scatter_staging_bytes(&self) -> u64 {
        match &self.kind {
            UpdateKind::Delta(plan) => plan.scatter_bytes,
            _ => 0,
        }
    }

    pub(in crate::canvas_wgpu) fn geometry_paging_cpu_ns(&self) -> u64 {
        match &self.kind {
            UpdateKind::Full(plan) => plan.mesh().geometry_paging_cpu_ns,
            _ => 0,
        }
    }
    pub(in crate::canvas_wgpu) fn full_cpu_timings(
        &self,
    ) -> Option<super::scene_upload::FullSceneCpuTimings> {
        match &self.kind {
            UpdateKind::Full(plan) => Some(plan.cpu_timings()),
            _ => None,
        }
    }
    pub(in crate::canvas_wgpu) fn full_preflight_timings_mut(
        &mut self,
    ) -> Option<&mut super::scene_upload::FullScenePreflightTimings> {
        match &mut self.kind {
            UpdateKind::Full(plan) => Some(plan.preflight_timings_mut()),
            _ => None,
        }
    }
    pub(in crate::canvas_wgpu) fn planning_cpu_ns(&self) -> u64 {
        self.planning_cpu_ns
    }
    pub(in crate::canvas_wgpu) fn is_delta(&self) -> bool {
        matches!(&self.kind, UpdateKind::Delta(_))
    }
    pub(in crate::canvas_wgpu) fn changed(&self) -> bool {
        !matches!(&self.kind, UpdateKind::Clean) || self.residency_bindings.is_some()
    }
    pub(in crate::canvas_wgpu) fn updates_lighting(&self) -> bool {
        match &self.kind {
            UpdateKind::Full(_) => true,
            UpdateKind::FullInstances(plan) => plan.updates_lighting(),
            _ => false,
        }
    }
    /// 只借同次获准计划的摘要，稳定帧O(1)、Delta O(k)，不另扫描全部对象。
    pub(in crate::canvas_wgpu) fn shading_changed(&self) -> bool {
        self.residency_bindings.is_some()
            || match &self.kind {
                UpdateKind::Full(_) => true,
                UpdateKind::FullInstances(plan) => plan.shading_changed(),
                UpdateKind::Delta(plan) => plan.shading_changed(),
                UpdateKind::Clean => false,
            }
    }
}
