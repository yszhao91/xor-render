//! 属性降级与对象字段局部计划；不变的表无需分配或上传。
use super::super::{
    gpu_scene::{ObjectTableDeltaPlan, TableUpload},
    instance_binding::INSTANCE_STRIDE,
    instances::{InstanceChanges, dirty_ranges},
    mesh::SceneMesh,
};
use super::InstanceBuffers;
use crate::canvas_wgpu::{CanvasRenderError, uploads::FrameUploads};
use std::ops::Range;

pub(in crate::canvas_wgpu::scene) enum InstanceUploadPlan {
    Storage(ObjectTableDeltaPlan),
    Attributes {
        ranges: Vec<Range<usize>>,
        records: u32,
        staging_bytes: u64,
    },
}
impl InstanceUploadPlan {
    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> u64 {
        match self {
            Self::Storage(plan) => plan.staging_bytes(),
            Self::Attributes { staging_bytes, .. } => *staging_bytes,
        }
    }
    pub(in crate::canvas_wgpu::scene) fn scatter_bytes(&self) -> u64 {
        match self {
            Self::Storage(plan) => plan.scatter_bytes(),
            _ => 0,
        }
    }
}
impl InstanceBuffers {
    pub(in crate::canvas_wgpu::scene) fn plan_delta_upload(
        &self,
        mesh: &SceneMesh,
        changes: &InstanceChanges,
        alignment: u64,
    ) -> Result<InstanceUploadPlan, CanvasRenderError> {
        match self {
            Self::SceneTables(tables) => Ok(InstanceUploadPlan::Storage(
                tables.plan_instance_delta(mesh, &changes.writes, &changes.metadata, alignment)?,
            )),
            Self::Attributes { .. } => {
                if changes
                    .writes
                    .iter()
                    .any(|(slot, _)| *slot as usize >= mesh.instances.len())
                    || changes.writes.windows(2).any(|p| p[0].0 >= p[1].0)
                {
                    return Err(CanvasRenderError::InvalidSceneInstance {
                        object_id: "__attributes".into(),
                        reason: "属性写槽必须在当前实例内且严格唯一有序",
                    });
                }
                let ranges = dirty_ranges(&changes.writes);
                let staging_bytes = ranges
                    .iter()
                    .try_fold(0_u64, |sum, range| {
                        u64::try_from(range.len())
                            .ok()
                            .and_then(|n| n.checked_mul(INSTANCE_STRIDE))
                            .and_then(|n| n.checked_add(8))
                            .and_then(|n| sum.checked_add(n))
                    })
                    .ok_or_else(super::budget::overflow)?;
                Ok(InstanceUploadPlan::Attributes {
                    ranges,
                    records: changes.writes.len() as u32,
                    staging_bytes,
                })
            }
        }
    }
    pub(in crate::canvas_wgpu::scene) fn commit_delta_upload(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        mesh: &SceneMesh,
        plan: InstanceUploadPlan,
    ) -> TableUpload {
        match (self, plan) {
            (Self::SceneTables(tables), InstanceUploadPlan::Storage(plan)) => {
                tables.commit_instance_delta(encoder, uploads, plan)
            }
            (
                Self::Attributes { buffer, lease, .. },
                InstanceUploadPlan::Attributes {
                    ranges, records, ..
                },
            ) => {
                let mut stats = TableUpload::default();
                for range in ranges {
                    let bytes = bytemuck::cast_slice(&mesh.instances[range.clone()]);
                    let before = uploads.copy_commands;
                    uploads.retain_resource(lease.clone());
                    uploads.write(encoder, buffer, range.start as u64 * INSTANCE_STRIDE, bytes);
                    stats.bytes += bytes.len() as u64;
                    stats.calls += uploads.copy_commands - before;
                }
                stats.records = records;
                stats
            }
            _ => unreachable!("设备实例路线在生命周期内固定"),
        }
    }
}
