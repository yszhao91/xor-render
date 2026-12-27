//! 页序号只在同一不可变目录内解释，不能证明跨版本Buffer身份。
use super::super::SceneVertex;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) struct GeometryPageSlot(pub u32);

/// 元素数是实际使用范围；GPU描述容量和全活预算由资源域单独计量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct GeometryPageExtent {
    pub(in crate::canvas_wgpu::scene) vertices: u32,
    pub(in crate::canvas_wgpu::scene) indices: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct GeometryDrawAddress {
    pub(in crate::canvas_wgpu::scene) page: GeometryPageSlot,
    pub(in crate::canvas_wgpu::scene) triangles: Range<u32>,
    pub(in crate::canvas_wgpu::scene) edges: Range<u32>,
}

pub(in crate::canvas_wgpu::scene) struct GeometryCpuPage {
    /// 非零时为表面与阴影的第二套索引起点，单位为 u32 元素。总容量仍由 indices 统一申报。
    pub(in crate::canvas_wgpu::scene) surface_offset: u32,
    /// 静态风动深度与投影专用索引。单位为 u32，零表示整页沿用主索引。
    pub(in crate::canvas_wgpu::scene) depth_offset: u32,
    /// 可选的连续位置流。模型局部 m，与本页 VB 一一对应，同一批次上传到 IB 尾部。
    pub(in crate::canvas_wgpu::scene) positions: Vec<[f32; 3]>,
    pub(in crate::canvas_wgpu::scene) vertices: Vec<SceneVertex>,
    pub(in crate::canvas_wgpu::scene) indices: Vec<u32>,
    pub(in crate::canvas_wgpu::scene) source_vertices: Option<Vec<u32>>,
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene) struct ScenePhysicalBin {
    pub(in crate::canvas_wgpu::scene) base_batch: u32,
    pub(in crate::canvas_wgpu::scene) geometry: GeometryDrawAddress,
}

/// 装配阶段仍为CPU全局范围，完成分页后才生成LOD物理目录。
pub(in crate::canvas_wgpu::scene) struct LogicalLodGeometry {
    pub(in crate::canvas_wgpu::scene) base_batch: u32,
    pub(in crate::canvas_wgpu::scene) level: u32,
    pub(in crate::canvas_wgpu::scene) sources: Range<u32>,
    pub(in crate::canvas_wgpu::scene) indices: Range<u32>,
    pub(in crate::canvas_wgpu::scene) edges: Range<u32>,
}
