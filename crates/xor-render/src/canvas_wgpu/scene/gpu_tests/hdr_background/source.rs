//! 保存实际原Cube level0六面字节，和同作者全景输入；不把预滤波当背景源。
use super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentTextureBinding;

pub(super) fn save(
    context: &Arc<GpuContext>,
    source: &EnvironmentTextureBinding,
    assets: &RenderAssetSnapshot,
) {
    let device = context.device();
    let size = source.texture.width();
    let stride = (size * 8).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E63 actual source Cube six-face level0 readback"),
        size: u64::from(stride) * u64::from(size) * 6,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &source.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(size),
            },
        },
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    context.queue().submit([encoder.finish()]);
    super::super::target_budget::support::wait(device);
    rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap();
    let raw = buffer
        .slice(..)
        .get_mapped_range()
        .chunks_exact(stride as usize)
        .flat_map(|row| row[..size as usize * 8].iter().copied())
        .collect::<Vec<_>>();
    buffer.unmap();
    super::super::image::save("e63-sky-source-cube-level0-six-faces", "rgba16f", &raw);
    super::super::image::save(
        "e63-sky-author-panorama",
        "rgba16f",
        assets.environments[0].rgba16f_le(),
    );
    super::super::image::save("e63-sky-source", "json", &serde_json::to_vec_pretty(&serde_json::json!({"cube_size":size,"layers":6,"format":"Rgba16Float","physical_mip_count":source.texture.mip_level_count(),"level0_bytes":raw.len(),"current_all_mips_capacity_bytes":source.lease.bytes(),"original_panorama_extent":[64,32],"purpose":"actual source Cube used by sky level0, distinct from GGX prefilter","precision":"source Cook algorithm unchanged; this contract does not remeasure its convergence"})).unwrap());
}
