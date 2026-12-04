//! 已完成纯计划/共同 prepare 后才复制；receipt 与真正分块日志同时封存。
use super::super::{
    CopyDomain, CopyFragmentReceipt, EnvironmentSourceRows, FrameUploads, ReplayableCopyReceipt,
    UploadTransfer, texture::TextureRowsLayout,
};

impl FrameUploads<'_> {
    pub(in crate::canvas_wgpu) fn write_probe_source_rows(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        rows: EnvironmentSourceRows<'_>,
        lease: &crate::canvas_wgpu::resource_budget::ResourceLease,
    ) -> ReplayableCopyReceipt {
        let first = self.transfers.len();
        let receipt = self.write_environment_source_rows(encoder, target, rows);
        for transfer in &mut self.transfers[first..] {
            let UploadTransfer::Texture(copy) = transfer else {
                unreachable!()
            };
            copy.target_lease = Some(lease.clone());
        }
        self.retain_resource(lease.clone());
        receipt
    }
    pub(in crate::canvas_wgpu) fn write_probe_parameters(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
        data: &[u8],
        lease: &crate::canvas_wgpu::resource_budget::ResourceLease,
    ) -> ReplayableCopyReceipt {
        assert_eq!(lease.bytes(), target.size());
        let first = self.transfers.len();
        let receipt = self.write_environment_parameters_packet(encoder, target, data);
        for transfer in &mut self.transfers[first..] {
            let UploadTransfer::Copy(copy) = transfer else {
                unreachable!()
            };
            copy.target_lease = Some(lease.clone());
        }
        self.retain_resource(lease.clone());
        receipt
    }

    /// rows 必须已在纯计划验证；这里无预算失败、无隐藏 Queue 写入。
    pub(in crate::canvas_wgpu) fn write_environment_source_rows(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        rows: EnvironmentSourceRows<'_>,
    ) -> ReplayableCopyReceipt {
        rows.validate(self.max_chunk_bytes())
            .expect("环境行纯计划必须先验证");
        assert_eq!([target.width(), target.height()], rows.full_extent);
        assert_eq!(target.format(), wgpu::TextureFormat::Rgba16Float);
        assert_eq!(target.depth_or_array_layers(), 1);
        self.assert_environment_source_admitted(rows.padded_bytes().expect("已验证行容量"));
        let first = self.transfers.len();
        self.write_texture_rows(
            encoder,
            target,
            0,
            rows.data,
            TextureRowsLayout {
                extent: [rows.full_extent[0], rows.row_count],
                origin_y: rows.origin_y,
                bytes_per_pixel: 8,
            },
        );
        let row_bytes = u64::from(rows.full_extent[0]) * 8;
        let mut fragments = Vec::new();
        for transfer in &mut self.transfers[first..] {
            let UploadTransfer::Texture(copy) = transfer else {
                unreachable!();
            };
            let start = u64::from(copy.first_row) * row_bytes;
            let end = start + u64::from(copy.rows) * row_bytes;
            let receipt =
                CopyFragmentReceipt::new(CopyDomain::EnvironmentSource, copy.bytes, start..end);
            copy.receipt = Some(receipt.clone());
            fragments.push(receipt);
        }
        ReplayableCopyReceipt::seal(
            CopyDomain::EnvironmentSource,
            rows.source_byte_range().expect("已验证原源范围"),
            fragments,
        )
    }

    /// 参数每次为完整64B，可能因4B合法 chunk 边界分为多个真实 BufferCopy。
    pub(in crate::canvas_wgpu) fn write_environment_params(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
        data: &[u8; 64],
    ) -> ReplayableCopyReceipt {
        self.write_environment_parameters_packet(encoder, target, data)
    }

    /// 原global64B或probe304B同一参数journal；真实分块receipt覆盖完整payload。
    pub(in crate::canvas_wgpu) fn write_environment_parameters_packet(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Buffer,
        data: &[u8],
    ) -> ReplayableCopyReceipt {
        assert!(matches!(data.len(), 64 | 304));
        assert!(target.size() >= data.len() as u64);
        let first = self.transfers.len();
        self.write(encoder, target, 0, data);
        let mut fragments = Vec::new();
        for transfer in &mut self.transfers[first..] {
            let UploadTransfer::Copy(copy) = transfer else {
                unreachable!();
            };
            let range = copy.target_offset..copy.target_offset + copy.size;
            let receipt =
                CopyFragmentReceipt::new(CopyDomain::EnvironmentParameters, copy.size, range);
            copy.receipt = Some(receipt.clone());
            fragments.push(receipt);
        }
        ReplayableCopyReceipt::seal(
            CopyDomain::EnvironmentParameters,
            0..data.len() as u64,
            fragments,
        )
    }
}
