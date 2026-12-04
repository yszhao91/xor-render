//! joint前固定候选与有界补丁；失败计划Drop退款，原业务状态不前移。
use super::{builder::BuildJob, warmup::WarmupPlan, *};
use crate::canvas_wgpu::{
    scene::{SceneRenderer, resources::SceneUpdatePlan},
    views::FrameViewsPlan,
};
use crate::production::{SpatialMaintenanceMode, SpatialMaintenanceSettings};
#[derive(Default)]
pub(in crate::canvas_wgpu) struct SpatialMaintenancePlan {
    pub(super) base: Option<AllocationIdentity>,
    pub(super) begin: Option<BuildJob>,
    pub(super) warmup: Option<WarmupPlan>,
    pub(super) transient_lease: Option<ResourceLease>,
    pub(super) publish: bool,
    pub(super) deferred: bool,
    pub(super) active: bool,
    pub(super) settings: SpatialMaintenanceSettings,
}
impl SpatialMaintenancePlan {
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.warmup.as_ref().map_or(0, |p| p.refit.staging_bytes())
    }
    pub(in crate::canvas_wgpu::scene) fn publishing(&self) -> bool {
        self.publish
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_spatial_maintenance(
        &self,
        device: &wgpu::Device,
        future: &SceneUpdatePlan,
        views: &FrameViewsPlan,
    ) -> SpatialMaintenancePlan {
        if self.config.spatial_maintenance != SpatialMaintenanceMode::Incremental
            || !views
                .views()
                .iter()
                .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad)
        {
            return SpatialMaintenancePlan::default();
        }
        let Some(v) = &self.visibility else {
            return SpatialMaintenancePlan::default();
        };
        let Some(old) = v.scene.as_ref().and_then(|s| s.hierarchy.as_ref()) else {
            return SpatialMaintenancePlan::default();
        };
        let base = old.lease.allocation_identity();
        let same = v.maintenance.base == Some(base);
        let settings = self.config.spatial_maintenance_settings;
        let mut out = SpatialMaintenancePlan {
            base: Some(base),
            settings,
            active: true,
            ..Default::default()
        };
        if !future.spatial_topology_stable() {
            return out;
        }
        if same && v.maintenance.job.as_ref().is_some_and(BuildJob::ready) {
            out.publish = true;
            return out;
        }
        if old.warmup.is_some() {
            // Delta的旧bounds不认证未来warmup；下一Clean帧再取同版当前权威值。
            if future.spatial_bounds_unchanged() {
                // 有界BTreeMap节点+输出Vec先保守预付；不在分配后才尝试收费。
                let bytes =
                    u64::from(settings.work_items_per_frame).min(old.tree.nodes.len() as u64) * 128;
                if let Ok(mut r) = v.budget.reserve(bytes) {
                    out.transient_lease = r.lease(bytes).ok();
                    if out.transient_lease.is_some() {
                        out.warmup = old.plan_warmup(&self.bounds, settings.work_items_per_frame);
                    }
                }
                out.deferred = out.warmup.is_none();
            }
            return out;
        }
        if same && v.maintenance.job.is_some() {
            return out;
        }
        let initial = if same {
            v.maintenance.initial_area
        } else {
            area(&old.tree)
        };
        let changed =
            old.refit_changed_sources
                .saturating_sub(if same { v.maintenance.changed } else { 0 });
        let growth =
            initial > 0.0 && area(&old.tree) > initial * f64::from(settings.root_area_growth);
        if changed >= u64::from(settings.changed_sources_before_rebuild) || growth {
            out.begin = BuildJob::new(
                &old.tree,
                &self.bounds,
                &v.budget,
                &device.limits(),
                v.scene.as_ref().unwrap().scan.bytes,
            );
            out.deferred = out.begin.is_none();
        }
        out
    }
}
