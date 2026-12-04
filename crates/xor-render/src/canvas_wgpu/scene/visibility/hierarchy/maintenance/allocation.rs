//! 先收费再fallible reserve；候选CPU、临时排序和GPU旧读者同原visibility账本。
use super::{
    builder::{BuildJob, Phase},
    *,
};
use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::bounds::SceneBounds};
fn reserve<T>(count: usize) -> Option<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(count).ok()?;
    Some(out)
}
impl BuildJob {
    pub(super) fn new(
        tree: &SpatialTree,
        bounds: &SceneBounds,
        budget: &ResourceBudget,
        limits: &wgpu::Limits,
        stats_offset: u64,
    ) -> Option<Self> {
        let n = tree.permutation.len();
        let s = bounds.len();
        let leaves = n.div_ceil(super::super::LEAF_ITEMS).max(1);
        let leaf_base = leaves.checked_next_power_of_two()?;
        let root_base = (leaf_base / super::super::ROOT_LEAVES).max(1);
        let roots = leaves.div_ceil(leaf_base / root_base);
        let nodes = leaf_base.checked_mul(2)?;
        let cpu = (nodes as u64)
            .checked_mul(48)?
            .checked_add((n as u64).checked_mul(12)?)?
            .checked_add(((s.checked_add(1)?) as u64).checked_mul(4)?)?
            .checked_add((roots as u64).checked_mul(4)?)?;
        // 候选GPU全容量提前收费；分批直接写mapped范围，不在完成帧再打包N项。
        let gpu = (nodes as u64)
            .checked_mul(48)?
            .checked_add((n as u64) * 4)?
            .checked_add((roots as u64) * 4)?
            .checked_add(32)?;
        if gpu
            > limits
                .max_buffer_size
                .min(limits.max_storage_buffer_binding_size)
        {
            return None;
        }
        let scratch = (n as u64)
            .checked_mul(16)?
            .checked_add((s as u64 + 1) * 4)?
            .checked_add(1024)?;
        let mut paid = budget
            .reserve(cpu.checked_add(scratch)?.checked_add(gpu)?)
            .ok()?;
        let cpu_lease = paid.lease(cpu).ok()?;
        let scratch_lease = paid.lease(scratch).ok()?;
        let gpu_lease = paid.lease(gpu).ok()?;
        let out = Self {
            tree: SpatialTree {
                build_cpu_ns: 0,
                nodes: reserve(nodes)?,
                permutation: reserve(n)?,
                roots: reserve(roots)?,
                draw_sources: reserve(n)?,
                source_offsets: reserve(s + 1)?,
                source_leaves: reserve(n)?,
            },
            a: reserve(n)?,
            b: reserve(n)?,
            cursors: reserve(s + 1)?,
            histogram: [0; 256],
            phase: Phase::Draws,
            at: 0,
            pass: 0,
            running: 0,
            draw_count: n,
            source_count: s,
            leaf_base,
            root_base,
            root_count: roots,
            cpu_lease,
            scratch_lease,
            gpu_lease,
            buffer: None,
            stats_offset,
        };
        // try_reserve_exact允许底层更大capacity；不能把超出预付的实际容量藏起来。
        if out.cpu_capacity_bytes() > cpu
            || (out.a.capacity() + out.b.capacity()) as u64 * 8
                + out.cursors.capacity() as u64 * 4
                + 1024
                > scratch
        {
            return None;
        }
        Some(out)
    }
}
