//! 冷目录仅引用CPU batch位置，不缓存跨版本BindGroup/PSO或复制材质字符串。
use super::super::GeometryPageSlot;
use std::ops::Range;

/// bins是原Args中的半开区间；base_batch仅用于绑定整个范围共用的材质和光栅状态。
#[derive(Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct IndirectRun {
    pub(in crate::canvas_wgpu::scene) bins: Range<u32>,
    pub(in crate::canvas_wgpu::scene) base_batch: u32,
    /// MDI消费固定VB/IB绑定；同材质的不同页必须切断范围。
    pub(in crate::canvas_wgpu::scene) page: GeometryPageSlot,
}

/// Pass/VS/拓扑由消费目录及实际绘制路由确定；视图、环境和样本数是整次调用状态。
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct RouteRuns {
    pub(in crate::canvas_wgpu::scene) surface: Vec<IndirectRun>,
    pub(in crate::canvas_wgpu::scene) wireframe_surface: Vec<IndirectRun>,
    pub(in crate::canvas_wgpu::scene) edges: Vec<IndirectRun>,
}

/// 未启用时保留默认空Vec；稳定帧只借用切片，不重新筛选或排列N个实例。
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct IndirectBatchRuns {
    pub(in crate::canvas_wgpu::scene) visible: RouteRuns,
    pub(in crate::canvas_wgpu::scene) lod: RouteRuns,
    /// 阴影独立caster Args的连续范围；不借用相机可见列表或LOD选择。
    pub(in crate::canvas_wgpu::scene) shadows: Vec<IndirectRun>,
}
