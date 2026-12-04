//! 同源地形浮点法线沿原纹理行上传，计入同一帧暂存及重放日志。
use super::FrameUploads;
impl FrameUploads<'_> {
    pub(in crate::canvas_wgpu) fn write_rgba32f_mip(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: (&wgpu::Texture, &super::ResourceLease),
        mip: u32,
        data: &[u8],
        extent: [u32; 2],
    ) {
        let (target, lease) = target;
        let first = self.transfers.len();
        self.write_texture_mip(encoder, target, mip, data, extent, 16);
        // Copy日志取消后仍可能重放；不能只保留纯draw读者票据。
        for transfer in &mut self.transfers[first..] {
            let super::UploadTransfer::Texture(copy) = transfer else {
                unreachable!()
            };
            copy.target_lease = Some(lease.clone());
        }
        self.retain_resource(lease.clone());
    }
}
