//! 实际7Buffer descriptor与票据逐项核对；live沿唯一共享可见性账号。
use super::*;
use crate::production::VisibilityBufferMemory;

impl GpuShadowCasters {
    pub(in crate::canvas_wgpu::scene) fn memory(&self) -> VisibilityBufferMemory {
        let sizes = self.buffers.each_ref().map(wgpu::Buffer::size);
        assert_eq!(sizes, self.leases.each_ref().map(ResourceLease::bytes));
        let current = self.capacity_bytes();
        VisibilityBufferMemory {
            recorded: true,
            current_capacity_bytes: current,
            live_capacity_bytes: self.budget.used_bytes(),
            budget_bytes: self.budget.limit_bytes(),
            retained_capacity_bytes: self.budget.used_bytes().saturating_sub(current),
            params_capacity_bytes: sizes[PARAMS],
            catalog_capacity_bytes: sizes[CATALOG],
            scan_stages_capacity_bytes: sizes[STAGES],
            scratch_capacity_bytes: sizes[SCRATCH],
            visible_capacity_bytes: sizes[VISIBLE],
            indirect_capacity_bytes: sizes[ARGS],
            bases_capacity_bytes: sizes[BASES],
            hierarchy_capacity_bytes: 0,
            shadow_caster_capacity_bytes: current,
            shadow_caster_family_count: self.family_count,
            draw_count: Default::default(),
        }
    }
}
