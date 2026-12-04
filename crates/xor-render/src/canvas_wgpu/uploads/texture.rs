//! 未压缩纹理逐mip与texel行上传；RGBA16F环境receipt继续走同一路径。
pub(super) use super::texture_copy::TextureCopy;
use super::{texture_blocks::TextureBlockLayout, texture_rows::BlockRows, *};

pub(super) struct TextureRowsLayout {
    pub extent: [u32; 2],
    pub origin_y: u32,
    pub bytes_per_pixel: u64,
}
impl FrameUploads<'_> {
    pub(in crate::canvas_wgpu) fn write_texture_mip(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        mip: u32,
        data: &[u8],
        extent: [u32; 2],
        bytes_per_pixel: u64,
    ) {
        self.write_texture_rows(
            encoder,
            target,
            mip,
            data,
            TextureRowsLayout {
                extent,
                origin_y: 0,
                bytes_per_pixel,
            },
        );
    }
    pub(super) fn write_texture_rows(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        mip: u32,
        data: &[u8],
        input: TextureRowsLayout,
    ) {
        let layout = TextureBlockLayout::for_format(target.format()).expect("已准入上传格式");
        assert_eq!((layout.width, layout.height), (1, 1));
        assert_eq!(layout.bytes, input.bytes_per_pixel);
        self.write_block_rows(
            encoder,
            target,
            mip,
            data,
            BlockRows {
                extent: input.extent,
                origin_y: input.origin_y,
                layout,
            },
        );
    }
}
