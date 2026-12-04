//! 从实际七Buffer读取当前费用；原Args与旧owner不在子项中重复计费。
use super::GpuDrawCount;
use crate::production::DrawCountBufferMemory;

impl GpuDrawCount {
    pub(in crate::canvas_wgpu::scene) fn memory(&self) -> DrawCountBufferMemory {
        let sizes = self.buffer_sizes();
        debug_assert_eq!(sizes, self.leases().each_ref().map(|lease| lease.bytes()));
        let catalog = self.catalog();
        let mut memory = DrawCountBufferMemory {
            recorded: true,
            current_capacity_bytes: sizes.into_iter().sum(),
            eligible_entries: catalog.command_count,
            eligible_runs: catalog.run_count,
            ..Default::default()
        };
        [
            memory.entries_capacity_bytes,
            memory.runs_capacity_bytes,
            memory.scratch_capacity_bytes,
            memory.packed_args_capacity_bytes,
            memory.counts_capacity_bytes,
            memory.params_capacity_bytes,
            memory.scan_stages_capacity_bytes,
        ] = sizes;
        memory
    }
}
