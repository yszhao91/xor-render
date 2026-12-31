//! 完整表计划通过统一准入后提交；不复制旧 GPU 表内容。
use super::{BudgetedGpuScenePlan, GpuSceneTables, TableUpload};
use crate::canvas_wgpu::uploads::FrameUploads;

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
        let records = updated_objects([
            &plan.transforms.ranges,
            &plan.appearances.ranges,
            &plan.metadata.ranges,
        ]);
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
        stats.records = records;
        stats
    }
}

/// 变换、外观、元数据按对象槽升序上传。同一槽写多张表只计一次。
fn updated_objects(mut tables: [&[std::ops::Range<usize>]; 3]) -> u32 {
    let (mut count, mut end) = (0_usize, 0_usize);
    while let Some(table) = tables
        .iter_mut()
        .filter(|rows| !rows.is_empty())
        .min_by_key(|rows| rows[0].start)
    {
        let range = &table[0];
        // 此前覆盖到 end（不含），只计本段超出的部分，跳过段间空洞。
        count += range.end.saturating_sub(end.max(range.start));
        end = end.max(range.end);
        *table = &table[1..];
    }
    u32::try_from(count).expect("已准入对象槽数受 u32 身份限制")
}

#[test]
fn uploaded_objects_match_all_three_table_masks() {
    // 每张表取 5 个槽的任意子集。独立按位或覆盖 32³ 个组合。
    let rows: Vec<Vec<_>> = (0_u32..32)
        .map(|mask| {
            (0..5)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| i..i + 1)
                .collect()
        })
        .collect();
    for (a, transforms) in rows.iter().enumerate() {
        for (b, appearances) in rows.iter().enumerate() {
            for (c, metadata) in rows.iter().enumerate() {
                assert_eq!(
                    updated_objects([transforms, appearances, metadata]),
                    (a | b | c).count_ones()
                );
            }
        }
    }
    // 交错、嵌套、相邻、空段与末尾空洞。
    assert_eq!(
        updated_objects([&[0..5, 10..12], &[1..3, 4..8], &[0..0, 8..9]]),
        11
    );
}
