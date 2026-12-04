//! 整帧业务joint成功后推进；取消只回收派生候选，旧树及原refit日志保持正确。
use super::*;
use crate::canvas_wgpu::{scene::SceneRenderer, uploads::FrameUploads};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_spatial_maintenance(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        mut plan: SpatialMaintenancePlan,
    ) {
        if !plan.active {
            return;
        }
        let Some(v) = &mut self.visibility else {
            return;
        };
        let Some(scene) = &mut v.scene else { return };
        let Some(old) = &mut scene.hierarchy else {
            return;
        };
        let id = old.lease.allocation_identity();
        let stats = &mut self.pending_resource_updates.spatial;
        if v.maintenance.base != Some(id) {
            v.maintenance = MaintenanceState {
                base: Some(id),
                initial_area: area(&old.tree),
                ..Default::default()
            };
        }
        // Full/恢复替换了真实allocation，不能把旧拓扑候选带到新source目录。
        if plan.base != Some(id) {
            return;
        }
        stats.maintenance_budget_deferred = plan.deferred;
        if plan.publish {
            let job = v.maintenance.job.take().expect("pure计划Ready候选");
            stats.maintenance_published = true;
            stats.tree_rebuilt = true;
            stats.build_cpu_ns = job.tree.build_cpu_ns;
            let new = job.into_hierarchy();
            scene.capacity_bytes = scene.capacity_bytes - old.capacity_bytes + new.capacity_bytes;
            *old = new;
            v.maintenance = MaintenanceState {
                base: Some(old.lease.allocation_identity()),
                ..Default::default()
            };
        } else if let Some(warmup) = plan.warmup.take() {
            stats.maintenance_work_items = warmup.work;
            stats.uploaded_node_bytes += old.commit_refit(encoder, uploads, warmup.refit);
            old.warmup = warmup.next;
            if old.warmup.is_none() {
                v.maintenance.initial_area = area(&old.tree);
            }
        } else {
            if let Some(mut begin) = plan.begin.take() {
                begin.initialize_gpu(device);
                v.maintenance.changed = old.refit_changed_sources;
                v.maintenance.job = Some(begin);
            }
            if let Some(job) = &mut v.maintenance.job {
                if !job.ready() {
                    stats.maintenance_work_items =
                        job.step_gpu(&old.tree, &self.bounds, plan.settings.work_items_per_frame);
                }
            }
        }
        stats.maintenance_pending = v.maintenance.job.is_some() || old.warmup.is_some();
        stats.maintenance_cpu_capacity_bytes =
            old.cpu_lease.as_ref().map_or(0, ResourceLease::bytes)
                + v.maintenance
                    .job
                    .as_ref()
                    .map_or(0, |j| j.cpu_lease.bytes() + j.scratch_lease.bytes());
    }
}
