//! 已装配实例更新的纯计划与消费；完整、Delta、诊断职责分开。
mod bounds_view;
mod commit;
mod delta;
mod diagnostics;
mod full;
mod glass_view;
mod hlod_view;
mod lod_view;
mod shadow_policy;
mod staging;
#[cfg(test)]
mod tests;

use super::{
    bounds::{BoundsChanges, SceneBounds},
    gpu_scene::MaterialDeltaPlan,
    instance_buffers::InstanceUploadPlan,
    instances::{validate_instance, InstanceChanges},
    visibility::{SpatialRebuildPlan, SpatialRefit},
    SceneRenderer,
};
#[cfg(test)]
use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot};
#[cfg(test)]
use crate::canvas_wgpu::uploads::FrameUploads;
#[cfg(test)]
use crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE;
use crate::canvas_wgpu::CanvasRenderError;

/// 兼容完整快照只刷新实例、来源边界与空间树；保留当前几何及身份。
pub(in crate::canvas_wgpu::scene) struct FullInstancePlan {
    changes: InstanceChanges,
    upload: InstanceUploadPlan,
    bounds: Option<SceneBounds>,
    spatial: Option<SpatialRebuildPlan>,
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
}

/// 局部计划拥有全部可失败预检结果；提交不能重新解析材料槽位。
pub(in crate::canvas_wgpu::scene) struct DeltaInstancePlan {
    changes: InstanceChanges,
    upload: InstanceUploadPlan,
    bounds: BoundsChanges,
    future_root: Option<super::bounds::SceneAabb>,
    materials: Option<MaterialDeltaPlan>,
    spatial: Option<SpatialRefit>,
    timing: diagnostics::DeltaPlanningTiming,
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
    pub(in crate::canvas_wgpu::scene) scatter_bytes: u64,
}

impl FullInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn shading_changed(&self) -> bool {
        self.changes.has_shading_changes
    }
    pub(in crate::canvas_wgpu::scene) fn updates_lighting(&self) -> bool {
        self.bounds.is_some()
    }
}

impl DeltaInstancePlan {
    pub(in crate::canvas_wgpu::scene) fn shading_changed(&self) -> bool {
        self.changes.has_shading_changes
    }
    pub(in crate::canvas_wgpu::scene) fn material_capacity(&self, current: u64) -> u64 {
        self.materials
            .as_ref()
            .map_or(current, |plan| plan.planned_capacity(current))
    }
}

impl SceneRenderer {
    /// 同一世界重定原点时将阴影格点平移到新局部系；更换来源则退休旧格点。
    pub(in crate::canvas_wgpu) fn reset_identity_scope(&mut self, origin_delta: Option<[f64; 3]>) {
        self.instance_buffers.reset_identity_scope();
        self.particles.reset_identity_scope();
        self.shadow_geometry.reset_anchors(origin_delta);
    }

    /// 兼容旧入口；整帧事务使用外层统一准入后直接消费相同 owned 计划。
    #[cfg(test)]
    pub(super) fn update_instances(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
    ) -> Result<bool, CanvasRenderError> {
        let Some(plan) = self.plan_full_instance_update(device, scene, gizmo)? else {
            return Ok(false);
        };
        uploads.prepare(
            device,
            staging::sum([FRAME_UNIFORM_RESERVE, plan.staging_bytes])?,
        )?;
        self.commit_full_instance_update(device, encoder, uploads, scene, plan);
        Ok(true)
    }

    /// 兼容已有真实 GPU 回归；新的整帧入口不能再次调用此处的 prepare。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn update_scene_delta(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        scene: &CanvasSceneSnapshot,
        indices: &std::collections::HashSet<usize>,
        gizmo: CanvasGizmoMode,
    ) -> Result<bool, CanvasRenderError> {
        let Some(plan) = self.plan_delta_instance_update(device, scene, indices, gizmo)? else {
            return Ok(false);
        };
        let bytes = staging::sum([FRAME_UNIFORM_RESERVE, plan.staging_bytes])?;
        let started = web_time::Instant::now();
        uploads.prepare(device, bytes)?;
        uploads.prepare_scatter(device, plan.scatter_bytes);
        self.pending_resource_updates
            .preparation
            .delta_capacity_prepare_cpu_ns += super::elapsed_ns(started);
        self.commit_delta_instance_update(device, encoder, uploads, plan);
        Ok(true)
    }

    fn validate_changes(&self, changes: &InstanceChanges) -> Result<(), CanvasRenderError> {
        for (slot, instance) in &changes.writes {
            validate_instance(
                instance,
                self.mesh.instance_objects[*slot as usize]
                    .as_deref()
                    .unwrap_or("__xor_gizmo"),
            )?;
        }
        Ok(())
    }
}
