//! 共同逐块行填帧暂存；保持原分块／重放，不分配整图padding副本。
use super::{texture_blocks::TextureBlockLayout, *};

pub(super) struct BlockRows {
    pub(super) extent: [u32; 2],
    pub(super) origin_y: u32,
    pub(super) layout: TextureBlockLayout,
}
impl FrameUploads<'_> {
    pub(super) fn write_block_rows(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        mip: u32,
        data: &[u8],
        input: BlockRows,
    ) {
        let BlockRows {
            extent,
            origin_y,
            layout,
        } = input;
        assert_eq!(
            TextureBlockLayout::for_format(target.format()),
            Some(layout)
        );
        assert!(origin_y.is_multiple_of(layout.height));
        let source_stride = layout.row_bytes(extent).expect("纯计划已校验块行字节");
        let stride = source_stride.div_ceil(256) * 256;
        let rows = layout.rows(extent);
        let physical = layout
            .physical_extent(extent)
            .expect("纯计划已校验physical尺寸");
        assert!(!extent.contains(&0) && stride <= self.pool.max_chunk);
        assert_eq!(data.len() as u64, source_stride * u64::from(rows));
        let mut row = 0_u32;
        for (chunk, used) in &mut self.chunks {
            if row == rows {
                break;
            }
            let aligned = used.div_ceil(256) * 256;
            if aligned > chunk.capacity {
                continue;
            }
            let count = ((chunk.capacity - aligned) / stride).min(u64::from(rows - row)) as u32;
            if count == 0 {
                continue;
            }
            let bytes = stride * u64::from(count);
            {
                let mut mapped = chunk.buffer.slice(..).get_mapped_range_mut();
                for local in 0..count as usize {
                    let source = (row as usize + local) * source_stride as usize;
                    let offset = aligned as usize + local * stride as usize;
                    mapped
                        .slice(offset..offset + source_stride as usize)
                        .copy_from_slice(&data[source..source + source_stride as usize]);
                    let padding = (stride - source_stride) as usize;
                    mapped
                        .slice(offset + source_stride as usize..offset + stride as usize)
                        .copy_from_slice(&[0; 256][..padding]);
                }
            }
            let copy = TextureCopy {
                source: super::texture_copy::TextureSource::Staging(chunk.buffer.clone()),
                target: target.clone(),
                offset: aligned,
                mip,
                first_row: origin_y
                    .checked_add(row.checked_mul(layout.height).expect("已验证块行原点"))
                    .expect("已验证目标范围"),
                width: physical[0],
                rows: count
                    .checked_mul(layout.height)
                    .expect("已验证physical行数"),
                buffer_rows: count,
                stride: stride as u32,
                bytes,
                receipt: None,
                target_lease: None,
            };
            copy.encode(encoder);
            self.transfers.push(UploadTransfer::Texture(copy));
            *used = aligned + bytes;
            self.bytes += bytes;
            self.copy_commands += 1;
            row += count;
        }
        assert_eq!(row, rows, "纹理上传前必须预留全部块行／对齐碎片");
    }
}
