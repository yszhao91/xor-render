//! 已准入实例计划的交换、完整上传和局部更新。
use super::super::resources::buffers::{BufferUploadTarget, upload_buffer};
use super::super::{
    gpu_scene::{MaterialDeltaPlan, TableUpload},
    mesh::SceneMesh,
};
use super::{InstanceBufferPlan, InstanceBuffers};
use crate::canvas_wgpu::uploads::FrameUploads;

impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn commit_material_delta(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: MaterialDeltaPlan,
    ) -> TableUpload {
        let Self::SceneTables(tables) = self else {
            unreachable!("材质表计划只用于 Storage")
        };
        tables.commit_material_delta(device, encoder, uploads, plan)
    }

    pub(in crate::canvas_wgpu::scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        mesh: &SceneMesh,
        plan: InstanceBufferPlan,
    ) -> TableUpload {
        match (self, plan) {
            (
                Self::Attributes {
                    buffer,
                    capacity,
                    used,
                    lease,
                    ..
                },
                InstanceBufferPlan::Attributes(plan),
            ) => {
                *used = std::mem::size_of_val(mesh.instances.as_slice()) as u64;
                let replacement = plan.replacement;
                let Some(plan) = plan.upload else {
                    return TableUpload::default();
                };
                debug_assert_eq!(plan.new_capacity, replacement.as_ref().map(|l| l.bytes()));
                if plan.required > 0 {
                    uploads.retain_resource(replacement.as_ref().unwrap_or(lease).clone());
                }
                let stats = upload_buffer(
                    device,
                    encoder,
                    uploads,
                    BufferUploadTarget {
                        buffer,
                        capacity,
                        label: "Xor production scene instance attributes",
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_SRC,
                    },
                    bytemuck::cast_slice(&mesh.instances),
                    plan,
                );
                if let Some(replacement) = replacement {
                    *lease = replacement;
                }
                TableUpload {
                    bytes: stats.bytes,
                    calls: u32::from(stats.bytes > 0),
                    reallocations: u32::from(stats.reallocated),
                    records: mesh.instances.len() as u32,
                    ..Default::default()
                }
            }
            (Self::SceneTables(tables), InstanceBufferPlan::SceneTables(plan)) => {
                tables.commit(device, encoder, uploads, *plan)
            }
            _ => unreachable!("设备实例布局在渲染器生命周期内固定"),
        }
    }
}
