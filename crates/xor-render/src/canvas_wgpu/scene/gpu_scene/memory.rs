//! 从实际Buffer descriptor读当前容量；账号另外记录旧host/cache/plan所有活版本。
use super::GpuSceneTables;
use crate::production::SceneTableBufferMemory;

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn memory(&self) -> SceneTableBufferMemory {
        SceneTableBufferMemory {
            transform_capacity_bytes: self.transforms.buffer.size(),
            appearance_capacity_bytes: self.appearances.buffer.size(),
            reference_capacity_bytes: self.references.buffer.size(),
            metadata_capacity_bytes: self.metadata.buffer.size(),
            material_parameters_capacity_bytes: self.materials.buffer.size(),
            bounds_capacity_bytes: self.bounds.as_ref().map_or(0, |b| b.table.buffer.size()),
            ..Default::default()
        }
    }
}
