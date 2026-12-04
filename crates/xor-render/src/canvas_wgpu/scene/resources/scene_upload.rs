//! 场景完整更新的只读计划、统一准入与资源提交；资产管理保持独立职责。

mod commit;
mod glass;
mod hlod;
mod layout;
#[cfg(test)]
mod plan;
mod preflight_timings;
mod prepare;
mod recovery;
mod staging;
mod timings;
pub(in crate::canvas_wgpu) use preflight_timings::FullScenePreflightTimings;
pub(in crate::canvas_wgpu) use timings::FullSceneCpuTimings;
#[cfg(test)]
mod tests;

use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot};
use crate::canvas_wgpu::scene::{
    SceneRenderer, bounds::SceneBounds, instance_buffers::InstanceBufferPlan, mesh::SceneMesh,
    visibility::VisibilityMeshPlan,
};
#[cfg(test)]
use crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE;
use crate::canvas_wgpu::{CanvasRenderError, uploads::FrameUploads};

/// 正常计划基于现有缓存；取消恢复基于固定布局的空 CPU/GPU 初值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum SceneResourceBase {
    Current,
    AuthoritativeRebuild,
}

/// 仅持有待提交的 CPU 数据；消费前须统一预留资产、场景与灯光的上传容量。
/// 计划绑定当前渲染器布局与身份状态，不可跨其他场景提交复用。
pub(in crate::canvas_wgpu) struct SceneResourcePlan {
    cpu_geometry_lease: Option<crate::canvas_wgpu::resource_budget::ResourceLease>,
    base: SceneResourceBase,
    next_mesh: SceneMesh,
    bounds: SceneBounds,
    geometry_plan: super::geometry_pages::AdmittedGeometryPagesPlan,
    visibility_plan: Option<VisibilityMeshPlan>,
    instance_plan: InstanceBufferPlan,
    material_binding_plan: super::super::materials::MaterialBindingPlan,
    /// 随原未发布计划携带的计时事实，不另存场景/资产或另建诊断账本。
    cpu_timings: FullSceneCpuTimings,
    /// 仅场景资源所需的暂存量；帧 Uniform 预留由调用者统一计入。
    pub(in crate::canvas_wgpu) staging_bytes: u64,
}

#[cfg(test)]
impl SceneRenderer {
    /// 现有资产的常规入口保留实例快路径；完整更新先计划，再统一准入和提交。
    pub(in crate::canvas_wgpu) fn encode_scene_resources(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
    ) -> Result<(), CanvasRenderError> {
        super::super::instances::validate_scene(scene)?;
        if self.update_instances(device, encoder, uploads, scene, gizmo_mode)? {
            return Ok(());
        }
        let mut plan = self.plan_full_scene_resources(
            device,
            scene,
            gizmo_mode,
            &self.asset_meshes,
            &self.material_library,
        )?;
        let staging_bytes =
            staging::checked_staging_sum([FRAME_UNIFORM_RESERVE, plan.staging_bytes])?;
        uploads.prepare(device, staging_bytes)?;
        plan.admit_identity_scope()?;
        self.commit_scene_resources(device, encoder, uploads, scene, gizmo_mode, plan);
        Ok(())
    }
}
