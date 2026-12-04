//! 当前实例缓存的只读容量与材质增量计划。
use super::super::resources::buffers::plan_buffer_upload;
use super::super::{gpu_scene::MaterialDeltaPlan, mesh::SceneMesh};
use super::{InstanceBufferPlan, InstanceBuffers};
use crate::canvas_scene::CanvasSceneSnapshot;
use crate::canvas_wgpu::CanvasRenderError;

impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn plan_material_delta(
        &self,
        device: &wgpu::Device,
        writes: &[(u32, super::super::materials::MaterialParameters)],
    ) -> Result<Option<MaterialDeltaPlan>, CanvasRenderError> {
        match self {
            Self::SceneTables(tables) => Ok(Some(tables.plan_material_delta(device, writes)?)),
            _ => Ok(None),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn plan(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        mesh: &SceneMesh,
        instances_changed: bool,
        bounds: &super::super::bounds::SceneBounds,
    ) -> Result<InstanceBufferPlan, CanvasRenderError> {
        match self {
            Self::Attributes {
                capacity, budget, ..
            } => Ok(InstanceBufferPlan::Attributes(
                super::budget::AttributeBufferPlan::admit(
                    instances_changed
                        .then(|| {
                            plan_buffer_upload(
                                "实例缓冲区",
                                std::mem::size_of_val(mesh.instances.as_slice()),
                                *capacity,
                                device.limits().max_buffer_size,
                            )
                        })
                        .transpose()?,
                    budget,
                    false,
                )?,
            )),
            Self::SceneTables(tables) => Ok(InstanceBufferPlan::SceneTables(Box::new(
                tables.plan(device, scene, mesh, bounds)?,
            ))),
        }
    }
}
