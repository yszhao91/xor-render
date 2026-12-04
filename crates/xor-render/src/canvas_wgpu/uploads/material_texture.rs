//! 材质分块复制借原帧journal的完成/重放事实；不另队列或伪造完成。
use super::{texture_rows::BlockRows, *};
mod staging;

impl FrameUploads<'_> {
    /// begin已限制挂起帧；与replay_pending逐项复制完全相同的同域费用。
    pub(in crate::canvas_wgpu) fn pending_material_texture_replay_bytes(&self) -> u64 {
        self.pool
            .pending
            .iter()
            .flat_map(|p| &p.frame.transfers)
            .filter_map(|t| {
                t.receipt()
                    .filter(|r| r.domain() == CopyDomain::MaterialTexture)
                    .map(|r| r.bytes())
            })
            .try_fold(0u64, u64::checked_add)
            .expect("所有真实复制费用已前置校验")
    }

    /// 数据是完整合法块行；origin/extent/padding由本次纯计划证明。
    pub(in crate::canvas_wgpu) fn write_streaming_texture_rows(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: (&wgpu::Texture, &ResourceLease),
        mip: u32,
        data: &[u8],
        extent: [u32; 2],
        origin_y: u32,
    ) -> ReplayableCopyReceipt {
        let (target, target_lease) = target;
        let layout = TextureBlockLayout::for_format(target.format()).expect("实际候选格式已准入");
        let row_bytes = layout.row_bytes(extent).expect("原行布局已校验");
        let first = self.transfers.len();
        self.write_block_rows(
            encoder,
            target,
            mip,
            data,
            BlockRows {
                extent,
                origin_y,
                layout,
            },
        );
        let mut fragments = Vec::new();
        for transfer in &mut self.transfers[first..] {
            let UploadTransfer::Texture(copy) = transfer else {
                unreachable!()
            };
            let start = u64::from(copy.first_row / layout.height) * row_bytes;
            let end = start + u64::from(copy.buffer_rows) * row_bytes;
            let receipt =
                CopyFragmentReceipt::new(CopyDomain::MaterialTexture, copy.bytes, start..end);
            copy.receipt = Some(receipt.clone());
            copy.target_lease = Some(target_lease.clone());
            fragments.push(receipt);
        }
        let start = u64::from(origin_y / layout.height) * row_bytes;
        ReplayableCopyReceipt::seal(
            CopyDomain::MaterialTexture,
            start..start + data.len() as u64,
            fragments,
        )
    }
}
