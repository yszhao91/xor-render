//! 完整表计划通过统一准入后提交；不复制旧 GPU 表内容。
use super::{BudgetedGpuScenePlan, GpuSceneTables, TableUpload};
use crate::canvas_wgpu::uploads::FrameUploads;
use std::collections::HashSet;

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: BudgetedGpuScenePlan,
    ) -> TableUpload {
        let BudgetedGpuScenePlan {
            plan,
            mut replacements,
            ..
        } = plan;
        let records: HashSet<_> = plan
            .transforms
            .ranges
            .iter()
            .chain(&plan.appearances.ranges)
            .chain(&plan.metadata.ranges)
            .flat_map(|range| range.clone())
            .collect();
        let mut stats = self.transforms.commit(
            device,
            encoder,
            uploads,
            plan.transforms,
            replacements[0].take(),
        );
        stats += self.appearances.commit(
            device,
            encoder,
            uploads,
            plan.appearances,
            replacements[1].take(),
        );
        stats += self.references.commit(
            device,
            encoder,
            uploads,
            plan.references,
            replacements[2].take(),
        );
        stats += self.metadata.commit(
            device,
            encoder,
            uploads,
            plan.metadata,
            replacements[3].take(),
        );
        let material_upload = self.materials.commit(
            device,
            encoder,
            uploads,
            plan.materials,
            replacements[4].take(),
        );
        stats.material_bytes = material_upload.bytes;
        stats.material_copy_commands = material_upload.calls;
        stats.reallocations += material_upload.reallocations;
        self.material_slots = plan.material_slots;
        self.identities = plan.identities;
        self.reset_scope = false;
        if let (Some(table), Some(bounds)) = (&mut self.bounds, plan.bounds) {
            let upload = table.commit(device, encoder, uploads, bounds, replacements[5].take());
            stats.bounds_bytes = upload.bytes;
            stats.bounds_calls = upload.calls;
            stats.reallocations += upload.reallocations;
        }
        stats.records = records.len() as u32;
        stats
    }
}
