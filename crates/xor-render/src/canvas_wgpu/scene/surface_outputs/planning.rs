//! 同版未来mesh的身份纯计划；获准票据在最终Scene提交前已经进入联合帧图。
use super::super::{
    resources::{SceneResourcePlan, SceneUpdatePlan},
    SceneRenderer,
};
use super::identity::SourceIdentityPlan;
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{
        resource_budget::{ResourceBudgetError, ResourceLease},
        uploads::FrameUploads,
        views::FrameViewsPlan,
        CanvasRenderError,
    },
    production::{AuxiliaryGraphBuffer, AuxiliaryGraphBufferUsage},
};

enum IdentityUpdate {
    Drop,
    Reuse(AuxiliaryGraphBuffer),
    Replace(SourceIdentityPlan, ResourceLease),
}
pub(in crate::canvas_wgpu) struct SceneSurfacePlan {
    outputs: CanvasAuxiliaryOutputs,
    identity: IdentityUpdate,
    pages: Option<ResourceLease>,
    replay: super::replay::Update,
}
impl SceneSurfacePlan {
    pub(in crate::canvas_wgpu) fn outputs(&self) -> CanvasAuxiliaryOutputs {
        self.outputs
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        match &self.identity {
            IdentityUpdate::Replace(plan, _) => plan.bytes,
            _ => 0,
        }
    }
    pub(in crate::canvas_wgpu) fn identity_graph_buffer(&self) -> Option<AuxiliaryGraphBuffer> {
        match &self.identity {
            IdentityUpdate::Drop => None,
            IdentityUpdate::Reuse(buffer) => Some(*buffer),
            IdentityUpdate::Replace(plan, lease) => Some(AuxiliaryGraphBuffer {
                allocation_id: lease.id(),
                logical_bytes: plan.bytes,
                usage: if plan.storage {
                    AuxiliaryGraphBufferUsage::Storage
                } else {
                    AuxiliaryGraphBufferUsage::Vertex
                },
            }),
        }
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_surface_outputs(
        &self,
        device: &wgpu::Device,
        scene_plan: &SceneUpdatePlan,
        snapshot: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
    ) -> Result<SceneSurfacePlan, CanvasRenderError> {
        self.plan_surface_identity(
            device,
            snapshot,
            scene_plan.mesh(self),
            views,
            scene_plan.catalog_changed(),
            false,
        )
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_surface_outputs(
        &self,
        device: &wgpu::Device,
        scene_plan: &SceneResourcePlan,
        snapshot: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
    ) -> Result<SceneSurfacePlan, CanvasRenderError> {
        self.plan_surface_identity(device, snapshot, scene_plan.mesh(), views, true, true)
    }
    fn plan_surface_identity(
        &self,
        device: &wgpu::Device,
        snapshot: &CanvasSceneSnapshot,
        mesh: &super::super::mesh::SceneMesh,
        views: &FrameViewsPlan,
        changed: bool,
        recovery: bool,
    ) -> Result<SceneSurfacePlan, CanvasRenderError> {
        let outputs = views.auxiliary_outputs();
        // 同一张身份图的计数仅服务一个表面视图。多视图继续从各自的完整绘制流读取。
        let active = outputs.normal_roughness
            && outputs.motion_vectors
            && outputs.object_id
            && views
                .views()
                .iter()
                .filter(|v| !v.auxiliary_outputs.is_empty())
                .count()
                == 1;
        let replay = super::replay::Update::plan(self, device, mesh, changed, active)?;
        super::motion_limits::validate(device, &self.pipelines, outputs)?;
        let pages = super::phase_pages::plan(self, device, outputs.motion_vectors, recovery)?;
        if !outputs.object_id {
            return Ok(SceneSurfacePlan {
                outputs,
                replay,
                pages,
                identity: IdentityUpdate::Drop,
            });
        }
        if !changed {
            if let Some(current) = &self.surface_identity {
                return Ok(SceneSurfacePlan {
                    outputs,
                    replay,
                    pages,
                    identity: IdentityUpdate::Reuse(current.graph_buffer()),
                });
            }
        }
        let plan = SourceIdentityPlan::new(
            &device.limits(),
            snapshot,
            mesh,
            self.pipelines.storage_instances,
        )?;
        // 恢复强制建立新owner：旧失效目录不能借同内容绕过COW恢复。
        if !recovery
            && self
                .surface_identity
                .as_ref()
                .is_some_and(|c| plan.matches(c))
        {
            return Ok(SceneSurfacePlan {
                outputs,
                replay,
                pages,
                identity: IdentityUpdate::Reuse(
                    self.surface_identity.as_ref().unwrap().graph_buffer(),
                ),
            });
        }
        let mut reservation = self
            .target_budget
            .reserve(plan.bytes)
            .map_err(|error| budget_error(error, plan.bytes, "生产帧附件与共享身份目录"))?;
        let lease = reservation
            .lease(plan.bytes)
            .map_err(|error| budget_error(error, plan.bytes, "生产帧附件与共享身份目录"))?;
        Ok(SceneSurfacePlan {
            outputs,
            replay,
            pages,
            identity: IdentityUpdate::Replace(plan, lease),
        })
    }
    pub(in crate::canvas_wgpu) fn commit_surface_outputs(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: SceneSurfacePlan,
    ) {
        if let Some(lease) = plan.pages {
            self.surface_outputs.pages = Some(super::phase_pages::create(device, lease));
        } else if !plan.outputs.motion_vectors {
            self.surface_outputs.pages = None;
        }
        plan.replay.commit(
            device,
            self.pipelines
                .split
                .as_ref()
                .and_then(|p| p.replay.as_ref()),
            &mut self.surface_outputs.replay,
        );
        match plan.identity {
            IdentityUpdate::Drop => self.surface_identity = None,
            IdentityUpdate::Reuse(_) => {}
            IdentityUpdate::Replace(identity, lease) => {
                self.surface_identity = Some(identity.create(
                    device,
                    self.surface_outputs.identity_layout(),
                    lease,
                    encoder,
                    uploads,
                ));
            }
        }
    }
}
pub(super) fn budget_error(
    error: ResourceBudgetError,
    bytes: u64,
    resource: &'static str,
) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource,
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        _ => CanvasRenderError::FrameTargetCapacityOverflow,
    }
}
