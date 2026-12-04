//! Upload→真实阶段→Copy在同一共享帧；只比较规范定义纹素和Copy范围外guard。
use super::super::shader_module::language_support as shared;
use super::fixture::{self as f, Owner, GUARD, PREFIX, ROW};
use std::sync::{atomic::Ordering, Arc};
use xor_gpu::GpuFrameEncoder;

pub(super) fn upload(
    frame: &mut GpuFrameEncoder,
    buffer: &wgpu::Buffer,
    target: &wgpu::Texture,
    size: [u32; 3],
) {
    frame.copy_buffer_to_texture(
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ROW),
                rows_per_image: Some(size[1]),
            },
        },
        target.as_image_copy(),
        f::extent(size),
    );
}
pub(super) fn finish(
    owner: &Arc<Owner>,
    mut frame: GpuFrameEncoder,
    target: usize,
    size: [u32; 2],
) -> (Vec<u8>, Vec<u32>, u64) {
    let buffer = owner.buffers.last().unwrap();
    frame.copy_texture_to_buffer(
        owner.textures[target].as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: PREFIX,
                bytes_per_row: Some(ROW),
                rows_per_image: Some(size[1]),
            },
        },
        f::extent([size[0], size[1], 1]),
    );
    assert!(Arc::ptr_eq(frame.context(), &owner.context));
    shared::register(owner, &mut frame);
    assert_eq!(owner.submitted.load(Ordering::Acquire), 0);
    let receipt = owner.context.submit_frame(frame.finish()).unwrap();
    assert!(Arc::ptr_eq(receipt.context(), &owner.context));
    assert_eq!(owner.submitted.load(Ordering::Acquire), receipt.sequence());
    let bytes = shared::read_buffer(&owner.context, buffer, &receipt);
    // 行间padding不当作纹素或语言数值；范围外完整前后guard仍必须原样。
    let prefix = &bytes[..PREFIX as usize];
    let suffix = &bytes[(PREFIX + u64::from(ROW * size[1])) as usize..];
    for guard in prefix
        .as_chunks::<4>()
        .0
        .iter()
        .chain(suffix.as_chunks::<4>().0)
    {
        assert_eq!(u32::from_le_bytes(*guard), GUARD);
    }
    let mut pixels = Vec::new();
    for row in 0..size[1] as usize {
        let start = PREFIX as usize + row * ROW as usize;
        for v in bytes[start..start + size[0] as usize * 16]
            .as_chunks::<4>()
            .0
        {
            pixels.push(u32::from_le_bytes(*v));
        }
    }
    (bytes, pixels, receipt.sequence())
}
