//! 原生产Depth32Float实际copy；回读保存每层而不新增另一阴影算法。
use super::*;
pub(super) fn depth(texture: &wgpu::Texture, ctx: &Arc<GpuContext>, label: &str) -> Vec<Vec<f32>> {
    let stride = texture.width() * 4;
    let layer = u64::from(stride) * u64::from(texture.height());
    let b = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("E82 actual local faces observer"),
        size: layer * u64::from(texture.depth_or_array_layers()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = ctx.device().create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::DepthOnly,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(texture.height()),
            },
        },
        texture.size(),
    );
    let (tx, rx) = std::sync::mpsc::channel();
    e.map_buffer_on_submit(&b, wgpu::MapMode::Read, .., move |r| {
        tx.send(r).unwrap();
    });
    ctx.queue().submit([e.finish()]);
    super::super::target_budget::support::wait(ctx.device());
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap()
        .unwrap();
    let bytes = b.slice(..).get_mapped_range().to_vec();
    b.unmap();
    super::super::image::save(label, "depth32f", &bytes);
    bytes
        .chunks(layer as usize)
        .map(|p| {
            p.as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect()
        })
        .collect()
}
pub(super) fn darkened(shadow: &[u8], bright: &[u8]) -> usize {
    shadow
        .as_chunks::<8>()
        .0
        .iter()
        .zip(bright.as_chunks::<8>().0)
        .filter(|(a, b)| {
            let sum = |p: &[u8; 8]| {
                p[..6]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| super::super::hdr_probe::half(u16::from_le_bytes(*b)))
                    .sum::<f64>()
            };
            sum(a) + 0.00001 < sum(b)
        })
        .count()
}
