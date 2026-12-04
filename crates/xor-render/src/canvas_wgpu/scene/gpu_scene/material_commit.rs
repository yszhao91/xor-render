//! 帧内先复制旧参数，再打补丁；全部变化字节来自该编码帧的暂存区。

use super::{
    GpuSceneTables, MaterialDeltaPlan, TableUpload,
    buffers::{create_buffer, ranges},
};
use crate::canvas_wgpu::uploads::FrameUploads;

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn commit_material_delta(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: MaterialDeltaPlan,
    ) -> TableUpload {
        let MaterialDeltaPlan { plan, replacement } = plan;
        debug_assert_eq!(
            plan.upload.new_capacity,
            replacement.as_ref().map(|l| l.bytes())
        );
        let mut stats = TableUpload::default();
        let old_bytes = self.material_used_bytes();
        if let Some(capacity) = plan.upload.new_capacity {
            let next = create_buffer(device, self.materials.label, capacity);
            if old_bytes > 0 {
                // COW源可能只剩已编码host持有；两端都随真实Copy保留到最后owner。
                uploads.retain_resource(self.materials.lease.clone());
                uploads.retain_resource(replacement.as_ref().expect("已获准COW目标").clone());
                uploads.copy_buffer(encoder, &self.materials.buffer, 0, &next, 0, old_bytes);
            }
            self.materials.buffer = next;
            self.materials.lease = replacement.expect("COW目标必须已获准");
            self.materials.capacity = capacity;
            stats.reallocations = 1;
            stats.material_copy_bytes = old_bytes;
        }
        self.materials.values.resize(plan.len, Default::default());
        let dirty = ranges(plan.writes.iter().map(|(slot, _)| *slot));
        for (slot, value) in plan.writes {
            self.materials.values[slot] = value;
        }
        for range in dirty {
            let data = bytemuck::cast_slice(&self.materials.values[range.clone()]);
            let before = uploads.copy_commands;
            uploads.retain_resource(self.materials.lease.clone());
            uploads.write(
                encoder,
                &self.materials.buffer,
                range.start as u64
                    * crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
                data,
            );
            stats.material_bytes += data.len() as u64;
            stats.material_copy_commands += uploads.copy_commands - before;
        }
        stats += self.references.update(encoder, uploads, plan.references);
        self.material_slots
            .free
            .truncate(self.material_slots.free.len() - plan.free_consumed);
        self.material_slots.free.extend(plan.freed);
        for (signature, _) in plan.removed {
            self.material_slots.keys.remove(&signature);
        }
        for (signature, slot) in plan.inserted {
            self.material_slots.keys.insert(signature, slot);
        }
        self.material_slots.counts.resize(plan.len, 0);
        for (slot, count) in plan.counts {
            self.material_slots.counts[slot] = count;
        }
        stats.records = 0;
        stats
    }
}
