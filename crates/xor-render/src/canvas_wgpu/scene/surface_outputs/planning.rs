//! 同版未来mesh的身份纯计划；获准票据在最终Scene提交前已经进入联合帧图。
use super::super::{
    SceneRenderer,
    resources::{SceneResourcePlan, SceneUpdatePlan},
};
use super::identity::SourceIdentityPlan;
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::{ResourceBudgetError, ResourceLease},
        uploads::FrameUploads,
        views::FrameViewsPlan,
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
            views.auxiliary_outputs(),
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
        self.plan_surface_identity(
            device,
            snapshot,
            scene_plan.mesh(),
            views.auxiliary_outputs(),
            true,
            true,
        )
    }
    fn plan_surface_identity(
        &self,
        device: &wgpu::Device,
        snapshot: &CanvasSceneSnapshot,
        mesh: &super::super::mesh::SceneMesh,
        outputs: CanvasAuxiliaryOutputs,
        changed: bool,
        recovery: bool,
    ) -> Result<SceneSurfacePlan, CanvasRenderError> {
        super::motion_limits::validate(device, &self.pipelines, outputs)?;
        if !outputs.object_id {
            return Ok(SceneSurfacePlan {
                outputs,
                identity: IdentityUpdate::Drop,
            });
        }
        if !changed {
            if let Some(current) = &self.surface_identity {
                return Ok(SceneSurfacePlan {
                    outputs,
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
                identity: IdentityUpdate::Reuse(
                    self.surface_identity.as_ref().unwrap().graph_buffer(),
                ),
            });
        }
        let mut reservation = self
            .target_budget
            .reserve(plan.bytes)
            .map_err(|error| budget_error(error, plan.bytes))?;
        let lease = reservation
            .lease(plan.bytes)
            .map_err(|error| budget_error(error, plan.bytes))?;
        Ok(SceneSurfacePlan {
            outputs,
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
fn budget_error(error: ResourceBudgetError, bytes: u64) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产帧附件与共享身份目录",
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        _ => CanvasRenderError::FrameTargetCapacityOverflow,
    }
}
