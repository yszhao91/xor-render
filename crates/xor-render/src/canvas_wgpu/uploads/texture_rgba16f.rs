//! 已验证的 HDR half 字节沿同一行分块引擎写入，不创建整图 padding 副本。
use super::FrameUploads;

impl FrameUploads<'_> {
    /// 输入为 little-endian RGBA16F；纯计划须先准入全部行与块间对齐容量。
    pub(in crate::canvas_wgpu) fn write_rgba16f_mip(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        mip: u32,
        data: &[u8],
        extent: [u32; 2],
    ) {
        self.write_texture_mip(encoder, target, mip, data, extent, 8);
    }
}
