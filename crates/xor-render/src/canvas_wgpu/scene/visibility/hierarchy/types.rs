//! GPU 节点与 CPU 派生索引的数据合同；无另一套业务身份。
use bytemuck::{Pod, Zeroable};

pub(super) const LEAF_ITEMS: usize = 64;
pub(super) const ROOT_LEAVES: usize = 4;

/// 48 B：原始世界 min/max 与子节点/排列范围；w=0 的未知边界保守保留。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(super) struct SpatialNode {
    pub(super) minimum: [f32; 4],
    pub(super) maximum: [f32; 4],
    pub(super) links: [u32; 4],
}

pub(in crate::canvas_wgpu::scene) struct SpatialTree {
    pub(super) build_cpu_ns: u64,
    pub(super) nodes: Vec<SpatialNode>,
    pub(super) permutation: Vec<u32>,
    pub(super) roots: Vec<u32>,
    pub(super) draw_sources: Vec<u32>,
    pub(super) source_offsets: Vec<u32>,
    pub(super) source_leaves: Vec<u32>,
}

pub(in crate::canvas_wgpu::scene) struct HierarchyState {
    pub(super) tree: SpatialTree,
    pub(super) cpu_lease: Option<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub(super) refit_changed_sources: u64,
    pub(super) warmup: Option<super::maintenance::Warmup>,
    pub(super) buffer: wgpu::Buffer,
    pub(super) capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene::visibility) lease:
        crate::canvas_wgpu::resource_budget::ResourceLease,
    #[cfg(test)]
    pub(super) stats_offset: u64,
}
