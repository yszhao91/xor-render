//! 固定容量状态机；没有最终整树sort、N规模clone或第三套对象身份。
use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Draws,
    Nodes,
    Offsets,
    Gather,
    Reset,
    Histogram,
    Prefix,
    Scatter,
    Permutation,
    Leaves,
    Parents,
    Roots,
    CsrPrefix,
    CsrScatter,
    Ready,
}
pub(super) struct BuildJob {
    pub(super) tree: SpatialTree,
    pub(super) a: Vec<[u32; 2]>,
    pub(super) b: Vec<[u32; 2]>,
    pub(super) cursors: Vec<u32>,
    pub(super) histogram: [u32; 256],
    pub(super) phase: Phase,
    pub(super) at: usize,
    pub(super) pass: u32,
    pub(super) running: u32,
    pub(super) draw_count: usize,
    pub(super) source_count: usize,
    pub(super) leaf_base: usize,
    pub(super) root_base: usize,
    pub(super) root_count: usize,
    // 真实Buffer先销毁，最后配对费用凭证再结束。
    pub(super) buffer: Option<wgpu::Buffer>,
    pub(super) cpu_lease: ResourceLease,
    pub(super) scratch_lease: ResourceLease,
    pub(super) gpu_lease: ResourceLease,
    pub(super) stats_offset: u64,
}
impl BuildJob {
    pub(super) fn ready(&self) -> bool {
        self.phase == Phase::Ready
    }
    pub(super) fn next(&mut self, phase: Phase) {
        self.phase = phase;
        self.at = 0;
    }
    pub(super) fn cpu_capacity_bytes(&self) -> u64 {
        let t = &self.tree;
        (t.nodes.capacity() * 48
            + (t.permutation.capacity()
                + t.roots.capacity()
                + t.draw_sources.capacity()
                + t.source_offsets.capacity()
                + t.source_leaves.capacity())
                * 4) as u64
    }
}
