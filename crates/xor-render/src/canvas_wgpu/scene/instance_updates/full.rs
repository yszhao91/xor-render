//! 完整快照的实例兼容计划；预检阶段不写场景、诊断或上传池。
use super::{FullInstancePlan, SceneRenderer, staging};
use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot};
use crate::canvas_wgpu::CanvasRenderError;

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn plan_full_instance_update(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
    ) -> Result<Option<FullInstancePlan>, CanvasRenderError> {
        if self.instance_buffers.scope_reset_pending() {
            return Ok(None);
        }
        let Some(changes) =
            self.instance_cache
                .plan_with_mesh(scene, gizmo, (&self.mesh, &self.instance_buffers))
        else {
            return Ok(None);
        };
        if changes.sources_remapped
            && (!self.mesh.skinning.actors.is_empty() || !self.mesh.hlod.groups.is_empty())
        {
            return Ok(None);
        }
        let bounds =
            (changes.has_pose_changes || changes.sources_remapped || self.skinning.has_dirty())
                .then(|| {
                    super::super::bounds::SceneBounds::build_with_lods(
                        scene,
                        &self.primitives,
                        &self.asset_meshes,
                        &self.resolved_mesh_lods,
                    )
                })
                .transpose()?;
        let bounds = bounds
            .map(|mut bounds| {
                let deformed = self.plan_skin_bounds(
                    &self.mesh,
                    scene,
                    &bounds,
                    super::super::bounds::BoundsChanges::empty(),
                    None,
                )?;
                bounds.commit(deformed);
                bounds.install_hlod_bounds(&self.mesh.hlod, self.config.geometry_budget_bytes)?;
                Ok::<_, CanvasRenderError>(bounds)
            })
            .transpose()?;
        self.validate_changes(&changes)?;
        let upload = self.instance_buffers.plan_delta_upload(
            &self.mesh,
            &changes,
            u64::from(device.limits().min_storage_buffer_offset_alignment),
        )?;
        let spatial = self
            .visibility
            .as_ref()
            .zip(bounds.as_ref())
            .map(|(visibility, bounds)| {
                visibility.plan_spatial_rebuild(&device.limits(), &self.mesh, bounds)
            })
            .transpose()?
            .flatten();
        let bytes = staging::instance_bytes(
            upload.staging_bytes(),
            changes.materials.len(),
            bounds.as_ref().map_or(0, |bounds| bounds.len()),
            spatial.as_ref().map_or(0, |plan| plan.staging_bytes),
        )?;
        Ok(Some(FullInstancePlan {
            changes,
            upload,
            bounds,
            spatial,
            staging_bytes: bytes,
        }))
    }
}
