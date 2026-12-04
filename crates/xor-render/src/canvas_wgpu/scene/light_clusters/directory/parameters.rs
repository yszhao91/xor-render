//! 冷布局参数按实际动态Uniform对齐；mapped-at-creation初始化，不进入取消Copy重放日志。
use super::{DirectoryLayout, ScanLevel};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct DirectoryParams {
    layout: [u32; 4],
    output: [u32; 4],
    scan: [u32; 4],
    execution: [u32; 4],
}
impl DirectoryParams {
    pub fn new(
        layout: DirectoryLayout,
        words: u32,
        level: ScanLevel,
        parent: u32,
        dispatch_x: u32,
    ) -> Self {
        Self {
            layout: [layout.tiles, words, layout.cells, layout.header_first],
            output: [
                layout.header_first,
                layout.ids_first,
                layout.ids_capacity,
                layout.sparse_limit,
            ],
            scan: [level.input, level.prefix, level.count, level.sums],
            execution: [dispatch_x, parent, 0, 0],
        }
    }
    pub fn bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
}
