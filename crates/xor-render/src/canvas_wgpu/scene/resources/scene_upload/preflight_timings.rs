//! 同一Full候选的前置互斥阶段，只持有限计时，不持有资源或第二账本。
#[derive(Clone, Copy, Default)]
pub(in crate::canvas_wgpu) struct FullScenePreflightTimings {
    pub asset_validation_ns: u64,
    pub asset_textures_ns: u64,
    pub asset_directory_ns: u64,
    pub lightmap_receivers_ns: u64,
    pub lightmap_textures_ns: u64,
    pub identity_scope_ns: u64,
    pub worker: Option<crate::production::SceneCpuWorkerReceipt>,
}
impl FullScenePreflightTimings {
    /// 只接纳原候选CPU租约所携receipt；后台成本不进入前台checked_total。
    pub(in crate::canvas_wgpu) fn with_worker_receipt(
        &mut self,
        receipt: crate::production::SceneCpuWorkerReceipt,
    ) {
        self.worker = Some(receipt);
    }
    pub(super) fn checked_total(self) -> Option<u64> {
        self.asset_validation_ns
            .checked_add(self.asset_textures_ns)
            .and_then(|n| n.checked_add(self.asset_directory_ns))
            .and_then(|n| n.checked_add(self.lightmap_receivers_ns))
            .and_then(|n| n.checked_add(self.lightmap_textures_ns))
            .and_then(|n| n.checked_add(self.identity_scope_ns))
    }
    pub(super) fn record(self, target: &mut crate::production::SceneCpuPreparationDiagnostics) {
        target.full_asset_validation_plan_cpu_ns = self.asset_validation_ns;
        target.full_asset_texture_plan_cpu_ns = self.asset_textures_ns;
        target.full_asset_directory_plan_cpu_ns = self.asset_directory_ns;
        target.full_lightmap_receiver_plan_cpu_ns = self.lightmap_receivers_ns;
        target.full_lightmap_texture_plan_cpu_ns = self.lightmap_textures_ns;
        target.full_identity_scope_cpu_ns = self.identity_scope_ns;
        target.scene_cpu_worker_receipt = self.worker;
        target.scene_cpu_preparation_origin = if self.worker.is_some() {
            crate::production::SceneCpuPreparationOrigin::Worker
        } else {
            crate::production::SceneCpuPreparationOrigin::Inline
        };
        target.scene_cpu_worker_domain_overrun_ns = self.worker.map_or(0, |receipt| {
            let geometry = receipt.geometry_cpu_ns.saturating_sub(receipt.total_cpu_ns);
            let paging = receipt
                .geometry_paging_cpu_ns
                .saturating_sub(receipt.geometry_cpu_ns);
            geometry.max(paging)
        });
    }
}
