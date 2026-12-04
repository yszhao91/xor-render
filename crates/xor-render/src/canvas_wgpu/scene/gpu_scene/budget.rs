//! GPU Scene四对象表、Storage参数及可选bounds共享全活账本；恢复不能更换账号。
use super::{GpuScenePlan, GpuSceneTables};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
};

pub(in crate::canvas_wgpu::scene) struct BudgetedGpuScenePlan {
    pub(super) plan: GpuScenePlan,
    pub(super) budget: ResourceBudget,
    pub(super) replacements: [Option<ResourceLease>; 6],
    pub(super) recovery_seeds: Option<[Option<ResourceLease>; 6]>,
}

impl GpuScenePlan {
    /// 全部CPU数据和设备限额验证之后，一次预留所有新增实际descriptor与恢复种子。
    pub(in crate::canvas_wgpu::scene) fn admit_buffer_budget(
        self,
        budget: &ResourceBudget,
        recovery: bool,
    ) -> Result<BudgetedGpuScenePlan, CanvasRenderError> {
        let capacities = [
            self.transforms.replacement_capacity(),
            self.appearances.replacement_capacity(),
            self.references.replacement_capacity(),
            self.metadata.replacement_capacity(),
            self.materials.replacement_capacity(),
            self.bounds
                .as_ref()
                .and_then(|b| b.table.replacement_capacity()),
        ];
        let seeds = recovery.then(|| {
            super::super::instance_buffers::budget::seed_parts(true, self.bounds.is_some())
        });
        let (replacements, recovery_seeds) =
            super::super::instance_buffers::budget::reserve_parts(budget, capacities, seeds)?;
        Ok(BudgetedGpuScenePlan {
            plan: self,
            budget: budget.clone(),
            replacements,
            recovery_seeds,
        })
    }
}

impl BudgetedGpuScenePlan {
    pub(in crate::canvas_wgpu::scene) fn planned_bounds_capacity(
        &self,
        current: u64,
    ) -> Option<u64> {
        self.plan.planned_bounds_capacity(current)
    }
    pub(in crate::canvas_wgpu::scene) fn planned_capacities(&self, current: [u64; 5]) -> [u64; 5] {
        self.plan.planned_capacities(current)
    }
    pub(in crate::canvas_wgpu::scene) fn lod_input_rows(&self) -> [u64; 3] {
        self.plan.lod_input_rows()
    }
    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> Result<u64, CanvasRenderError> {
        self.plan.staging_bytes()
    }
    pub(in crate::canvas_wgpu::scene) fn admit_recovery_scope(
        &mut self,
    ) -> Result<(), CanvasRenderError> {
        self.plan.admit_recovery_scope()
    }
    /// 恢复种子只消费一次；create不能reserve、取新身份或用同凭证创建第二份Buffer。
    pub(in crate::canvas_wgpu::scene) fn create_initial_tables(
        &mut self,
        device: &wgpu::Device,
    ) -> GpuSceneTables {
        let seeds = self
            .recovery_seeds
            .take()
            .expect("恢复必须整批准入全部种子且只消费一次");
        GpuSceneTables::new_recovery(
            device,
            self.budget.clone(),
            seeds,
            self.plan.identities.scope(),
        )
    }
}
