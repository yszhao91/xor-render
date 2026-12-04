//! 每个派生raw句柄的调用者始终持opaque配对owner；无裸GPU观察者延长未计费寿命。
use super::*;
use std::time::Duration;

pub(super) fn bytes(
    texture: &wgpu::Texture,
    mip: u32,
    layer: u32,
    bpp: u32,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let width = (texture.width() >> mip).max(1);
    let height = (texture.height() >> mip).max(1);
    let row = width * bpp;
    let stride = row.div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E40独立raw readback"),
        size: u64::from(stride) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: mip,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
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
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    queue.submit([encoder.finish()]);
    frame::wait(device);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let bytes = buffer
        .slice(..)
        .get_mapped_range()
        .chunks_exact(stride as usize)
        .flat_map(|line| line[..row as usize].iter().copied())
        .collect();
    buffer.unmap();
    bytes
}
pub(super) fn compare(
    actual: &EnvironmentPreparationGpuOutputs,
    expected: &EnvironmentPreparationGpuOutputs,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) {
    assert_eq!(
        (
            actual.diffuse_size,
            actual.prefilter_size,
            actual.prefilter_mip_count,
            actual.dfg_size
        ),
        (32, 256, 9, 128)
    );
    assert_eq!(
        (
            actual.diffuse_size,
            actual.prefilter_size,
            actual.prefilter_mip_count,
            actual.dfg_size
        ),
        (
            expected.diffuse_size,
            expected.prefilter_size,
            expected.prefilter_mip_count,
            expected.dfg_size
        )
    );
    for (kind, a, b, mips, faces) in [
        ("diffuse", &actual.diffuse, &expected.diffuse, 1, 6),
        ("prefilter", &actual.prefilter, &expected.prefilter, 9, 6),
        ("dfg", &actual.dfg, &expected.dfg, 1, 1),
    ] {
        assert_eq!(a.format(), wgpu::TextureFormat::Rgba16Float);
        assert_eq!(b.format(), a.format());
        assert_eq!((a.mip_level_count(), b.mip_level_count()), (mips, mips));
        for mip in 0..mips {
            for face in 0..faces {
                let actual = bytes(a, mip, face, 8, device, queue);
                let expected = bytes(b, mip, face, 8, device, queue);
                let tag = format!("{label}-{kind}-m{mip}-f{face}");
                support::save(&format!("{tag}-actual"), "rgba16f", &actual);
                support::save(&format!("{tag}-sync"), "rgba16f", &expected);
                assert_eq!(actual, expected, "{tag} 不允许另设质量容差");
                for word in actual.as_chunks::<2>().0 {
                    assert_ne!(u16::from_le_bytes(*word) & 0x7c00, 0x7c00, "{tag} 必须有限");
                }
            }
        }
    }
}
