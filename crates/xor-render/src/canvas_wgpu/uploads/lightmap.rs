//! Lightmap实Copy沿原journal；不混入自动材质候选流送额度或环境Cook来源额度。
use super::{CopyDomain, CopyFragmentReceipt, FrameUploads, ResourceLease, UploadTransfer};
impl FrameUploads<'_> {
    pub(in crate::canvas_wgpu) fn write_lightmap(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: (&wgpu::Texture, &ResourceLease),
        data: &[u8],
        extent: [u32; 2],
    ) {
        let (target, lease) = target;
        // 帧持有目标到实际完成。每个分块还必须给后续帧图提供同一次分配的身份。
        self.retain_resource(lease.clone());
        let first = self.transfers.len();
        self.write_rgba16f_mip(encoder, target, 0, data, extent);
        for transfer in &mut self.transfers[first..] {
            let UploadTransfer::Texture(copy) = transfer else {
                unreachable!()
            };
            let start = u64::from(copy.first_row) * u64::from(extent[0]) * 8;
            let end = start + u64::from(copy.rows) * u64::from(extent[0]) * 8;
            copy.target_lease = Some(lease.clone());
            copy.receipt = Some(CopyFragmentReceipt::new(
                CopyDomain::LightmapTexture,
                copy.bytes,
                start..end,
            ));
        }
    }
}
