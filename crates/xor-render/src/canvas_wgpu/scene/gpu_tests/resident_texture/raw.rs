//! 读取真实生产asset各mip；COPY_SRC仅由cfg(test)开启，不冒称发布纹理用途。
use super::*;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn mip(
    owner: &TextureOwner,
    level: u32,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let texture = &owner.0;
    assert!(texture.usage().contains(wgpu::TextureUsages::COPY_SRC));
    let width = (texture.width() >> level).max(1);
    let height = (texture.height() >> level).max(1);
    let stride = (width * 4).div_ceil(256) * 256;
    let target = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("常驻真实mip独立回读"),
        size: u64::from(stride) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &target,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&target, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    queue.submit([encoder.finish()]);
    frame::wait(device);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let bytes = target
        .slice(..)
        .get_mapped_range()
        .chunks_exact(stride as usize)
        .flat_map(|row| row[..(width * 4) as usize].iter().copied())
        .collect();
    target.unmap();
    bytes
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn assert_asset(
    owner: &TextureOwner,
    asset: &RenderTextureAsset,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) {
    assert_eq!(owner.0.mip_level_count(), asset.mips.len() as u32);
    assert_eq!(owner.1.bytes(), fixtures::cost(asset));
    for (level, expected) in asset.mips.iter().enumerate() {
        let actual = mip(owner, level as u32, device, queue);
        super::super::image::save(&format!("{label}-mip{level}"), "rgba", &actual);
        assert_eq!(
            actual.as_slice(),
            expected.rgba8.as_ref(),
            "真实asset mip={level}"
        );
    }
}
