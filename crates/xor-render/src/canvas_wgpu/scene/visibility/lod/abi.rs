//! 字节合同与作者链输入；source draw和候选索引不能混用。
use crate::canvas_wgpu::scene::mesh::{GeometryDrawAddress, GeometryPageExtent};
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct LodSource {
    pub(in crate::canvas_wgpu::scene) local_min: [f32; 4],
    pub(in crate::canvas_wgpu::scene) local_max: [f32; 4],
    /// 首误差行、层数、允许选粗层、风Lipschitz位(floatbits，0兼容1)；隐式base0在首行。
    pub(in crate::canvas_wgpu::scene) levels: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct LodError {
    pub(in crate::canvas_wgpu::scene) value: [f32; 4],
}

/// 每个逻辑owner逐level输入全部相邻页片段；同level只分配一次候选区间。
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene) struct LodBinInput {
    pub(in crate::canvas_wgpu::scene) base_batch: u32,
    /// 固定片段为层号；可变地形槽用高位标记后存完整选择表的行偏移。
    pub(in crate::canvas_wgpu::scene) level: u32,
    pub(in crate::canvas_wgpu::scene) sources: Range<u32>,
    pub(in crate::canvas_wgpu::scene) geometry: GeometryDrawAddress,
}

pub(in crate::canvas_wgpu::scene) struct LodCatalogInput<'a> {
    /// 单个地形来源的完整页内三角/边/顶点偏移表，按GPU选择序号索引。
    pub(in crate::canvas_wgpu::scene) terrain_choices: &'a [[u32; 8]],
    pub(in crate::canvas_wgpu::scene) sources: &'a [LodSource],
    pub(in crate::canvas_wgpu::scene) errors: &'a [LodError],
    pub(in crate::canvas_wgpu::scene) bins: &'a [LodBinInput],
    /// 同次cold packing的used元素布局；只借用，不能逐帧collect第二份页目录。
    pub(in crate::canvas_wgpu::scene) pages: &'a [GeometryPageExtent],
}

pub(super) const PARAM_BYTES: u64 = 224;

/// 普通层号只用低位；置位时低位为地形选择表中的首行。
pub(in crate::canvas_wgpu::scene) const TERRAIN_CHOICE_BIT: u32 = 1 << 31;

impl LodBinInput {
    pub(in crate::canvas_wgpu::scene) fn terrain_choice_offset(&self) -> Option<u32> {
        (self.level & TERRAIN_CHOICE_BIT != 0).then_some(self.level & !TERRAIN_CHOICE_BIT)
    }
}
