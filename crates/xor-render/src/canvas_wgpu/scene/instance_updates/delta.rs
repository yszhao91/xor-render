//! k 规模只读 Delta：一次排序、矩阵共享、材料 COW 与空间 refit。
use super::{diagnostics::DeltaPlanningTiming, staging, DeltaInstancePlan, SceneRenderer};
use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot};
use crate::canvas_wgpu::CanvasRenderError;
use std::collections::HashSet;
use web_time::Instant;

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn plan_delta_instance_update(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        indices: &HashSet<usize>,
        gizmo: CanvasGizmoMode,
    ) -> Result<Option<DeltaInstancePlan>, CanvasRenderError> {
        // scope reset 后不能用旧引用表生成可提交的局部计划。
        if self.instance_buffers.scope_reset_pending() {
            return Ok(None);
        }
        let instance_started = Instant::now();
        let mut ordered = indices.iter().copied().collect::<Vec<_>>();
        ordered.sort_unstable();
        let Some(changes) = self.instance_cache.plan_delta_with_mesh(
            scene,
            &ordered,
            gizmo,
            self.pipelines.storage_instances,
            (&self.mesh, &self.instance_buffers),
        ) else {
            return Ok(None);
        };
        let instance_cpu_ns = super::super::elapsed_ns(instance_started);
        let bounds_started = Instant::now();
        let bounds = if changes.has_pose_changes {
            let Some(bounds) =
                self.bounds
                    .plan_delta_prepared(scene, &ordered, changes.prepared_transforms())?
            else {
                return Ok(None);
            };
            bounds
        } else {
            super::super::bounds::BoundsChanges::empty()
        };
        let bounds =
            self.plan_skin_bounds(&self.mesh, scene, &self.bounds, bounds, Some(&ordered))?;
        let bounds = self.bounds.plan_hlod_bounds(bounds)?;
        let future_root = self.bounds.preview_root(&bounds);
        let bounds_cpu_ns = super::super::elapsed_ns(bounds_started);
        let validation_started = Instant::now();
        self.validate_changes(&changes)?;
        let upload = self.instance_buffers.plan_delta_upload(
            &self.mesh,
            &changes,
            u64::from(device.limits().min_storage_buffer_offset_alignment),
        )?;
        let validation_cpu_ns = super::super::elapsed_ns(validation_started);
        let material_started = Instant::now();
        let materials = if changes.materials.is_empty() {
            None
        } else {
            self.instance_buffers
                .plan_material_delta(device, &changes.materials)?
        };
        let material_cpu_ns = super::super::elapsed_ns(material_started);
        let refit_started = Instant::now();
        let spatial = self
            .visibility
            .as_ref()
            .and_then(|visibility| visibility.scene.as_ref())
            .and_then(|scene| scene.hierarchy.as_ref())
            .filter(|_| !bounds.is_empty())
            .map(|hierarchy| hierarchy.plan_refit(&self.bounds, &bounds));
        let refit_cpu_ns = if spatial.is_some() {
            super::super::elapsed_ns(refit_started)
        } else {
            0
        };
        let staging_bytes = staging::instance_bytes(
            upload.staging_bytes(),
            changes.materials.len(),
            bounds.len(),
            spatial.as_ref().map_or(0, |plan| plan.staging_bytes()),
        )?;
        let scatter_bytes = staging::instance_bytes(
            upload.scatter_bytes(),
            changes.materials.len(),
            bounds.len(),
            spatial.as_ref().map_or(0, |plan| plan.staging_bytes()),
        )?;
        Ok(Some(DeltaInstancePlan {
            changes,
            upload,
            bounds,
            future_root,
            materials,
            spatial,
            staging_bytes,
            scatter_bytes,
            timing: DeltaPlanningTiming {
                instance_cpu_ns: instance_cpu_ns.saturating_add(validation_cpu_ns),
                bounds_cpu_ns,
                material_cpu_ns,
                refit_cpu_ns,
            },
        }))
    }
}
