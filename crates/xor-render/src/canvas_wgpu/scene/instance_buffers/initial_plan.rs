//! 权威恢复从固定布局初值规划，既不借旧容量，也不创建临时 GPU。
#[cfg(test)]
mod tests;
use super::super::{
    bounds::SceneBounds, gpu_scene::GpuScenePlan, instance_binding::INSTANCE_STRIDE,
    mesh::SceneMesh, resources::buffers::plan_buffer_upload,
};
use super::{InstanceBufferPlan, InstanceBuffers};
use crate::canvas_scene::CanvasSceneSnapshot;
use crate::canvas_wgpu::CanvasRenderError;

impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn plan_initial(
        limits: &wgpu::Limits,
        storage: bool,
        visibility: bool,
        scene: &CanvasSceneSnapshot,
        mesh: &SceneMesh,
        bounds: &SceneBounds,
        budget: &crate::canvas_wgpu::resource_budget::ResourceBudget,
    ) -> Result<InstanceBufferPlan, CanvasRenderError> {
        if storage {
            return Ok(InstanceBufferPlan::SceneTables(Box::new(
                GpuScenePlan::plan_initial(limits, visibility, scene, mesh, bounds)?
                    .admit_buffer_budget(budget, true)?,
            )));
        }
        if INSTANCE_STRIDE > limits.max_buffer_size {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "实例缓冲区",
                required_bytes: INSTANCE_STRIDE,
                max_bytes: limits.max_buffer_size,
            });
        }
        let plan = (!mesh.instances.is_empty())
            .then(|| {
                plan_buffer_upload(
                    "实例缓冲区",
                    std::mem::size_of_val(mesh.instances.as_slice()),
                    INSTANCE_STRIDE,
                    limits.max_buffer_size,
                )
            })
            .transpose()?;
        Ok(InstanceBufferPlan::Attributes(
            super::budget::AttributeBufferPlan::admit(plan, budget, true)?,
        ))
    }
}

impl InstanceBufferPlan {
    /// 与同一获准GPU Scene计划共用边界容量，恢复调用方传32B固定种子。
    pub(in crate::canvas_wgpu::scene) fn planned_bounds_capacity(
        &self,
        current: u64,
    ) -> Option<u64> {
        match self {
            Self::Attributes(_) => None,
            Self::SceneTables(plan) => plan.planned_bounds_capacity(current),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn lod_input_rows(&self) -> [u64; 3] {
        match self {
            Self::Attributes(_) => [0; 3],
            Self::SceneTables(plan) => plan.lod_input_rows(),
        }
    }

    /// 固定实例布局的只读未来 Storage 容量；Attributes 不提供此绑定域。
    pub(in crate::canvas_wgpu::scene) fn planned_storage_capacities(
        &self,
        current: [u64; 5],
    ) -> Option<[u64; 5]> {
        match self {
            Self::Attributes(_) => None,
            Self::SceneTables(plan) => Some(plan.planned_capacities(current)),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> Result<u64, CanvasRenderError> {
        match self {
            Self::Attributes(plan) => plan.upload.map_or(Ok(0), |plan| {
                plan.required
                    .checked_add(8)
                    .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                        resource: "场景上传暂存算术",
                        required_bytes: u64::MAX,
                        max_bytes: u64::MAX - 1,
                    })
            }),
            Self::SceneTables(plan) => plan.staging_bytes(),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn admit_recovery_scope(
        &mut self,
    ) -> Result<(), CanvasRenderError> {
        match self {
            Self::Attributes(_) => Ok(()),
            Self::SceneTables(plan) => plan.admit_recovery_scope(),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn create_initial_buffers(
        &mut self,
        device: &wgpu::Device,
    ) -> InstanceBuffers {
        match self {
            Self::Attributes(plan) => InstanceBuffers::new_attributes_admitted(
                device,
                plan.budget.clone(),
                plan.recovery_seed
                    .take()
                    .expect("恢复必须整批准入144B属性seed且只消费一次"),
            ),
            Self::SceneTables(plan) => {
                InstanceBuffers::SceneTables(Box::new(plan.create_initial_tables(device)))
            }
        }
    }
}
