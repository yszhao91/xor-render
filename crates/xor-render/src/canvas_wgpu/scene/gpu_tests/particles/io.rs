//! 独立回读仅复制真正GPU结果；不调用renderer、不推进原提交历史。
use super::*;
pub(super) fn reject(pending: fixture::Pending, context: &Arc<xor_gpu::GpuContext>) {
    assert!(context.submit_frame(pending.frame.finish()).is_err());
    // 函数返回时释放该失败候选的全部观察器，不污染last-reader退款合同。
}
pub(super) fn copy_texture(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::Texture,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("E98 immutable real reactive"),
        size: source.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: source.format(),
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    encoder.copy_texture_to_texture(
        source.as_image_copy(),
        texture.as_image_copy(),
        source.size(),
    );
    texture
}
pub(super) fn buffer(
    context: &Arc<xor_gpu::GpuContext>,
    source: &wgpu::Buffer,
    bytes: u64,
) -> Vec<u8> {
    let device = context.device();
    let target = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("E98 actual particles/args observer"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(source, 0, &target, 0, bytes);
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&target, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    context.queue().submit([encoder.finish()]);
    super::super::target_budget::support::wait(device);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let result = target.get_mapped_range(..).to_vec();
    target.unmap();
    result
}
pub(super) fn verify(
    pending: fixture::Pending,
    context: &Arc<xor_gpu::GpuContext>,
    count: u32,
    label: &str,
) -> u64 {
    let receipt = context.submit_frame(pending.frame.finish()).unwrap();
    let args = buffer(context, &pending.args, 16);
    let words = args
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect::<Vec<_>>();
    assert_eq!(words, [6, count, 0, 0], "真正compact写入drawIndirect实例数");
    let live = buffer(context, &pending.live, u64::from(count) * 4);
    let mut indices = live
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect::<Vec<_>>();
    indices.sort_unstable();
    assert_eq!(
        indices,
        (0..count).collect::<Vec<_>>(),
        "原子压紧不能丢失或重复存活源槽"
    );
    let raw = buffer(context, &pending.particles.0, 8192);
    for index in 0..count as usize {
        let f = |word: usize| {
            f32::from_le_bytes(
                raw[index * 64 + word * 4..index * 64 + word * 4 + 4]
                    .try_into()
                    .unwrap(),
            )
        };
        let expected = ((count - 1 - index as u32) / 2) as f64 / 60.0
            + if index % 2 == 0 { 1.0 / 120.0 } else { 0.0 };
        assert!(
            (f(1) as f64 - expected).abs() < 1e-5 && (f(3) as f64 - expected).abs() < 1e-5,
            "实际CS position/age与独立固定步参考不同"
        );
        assert_eq!([f(0), f(2), f(8), f(9), f(10)], [0., 0., 4., 1., 0.5]);
    }
    let read = |texture: &wgpu::Texture, bpp| {
        super::super::target_budget::support::read(texture, bpp, context.device(), context.queue())
    };
    let hdr = read(&pending.hdr, 8);
    let reactive = read(&pending.reactive, 1);
    let rgba = read(&pending.output, 4);
    assert!(
        hdr.as_chunks::<8>()
            .0
            .iter()
            .filter(|p| u16::from_le_bytes([p[0], p[1]]) > 0)
            .count()
            > 16,
        "真实HDR不得全黑或只有CPU粒子标记"
    );
    assert!(
        reactive.iter().filter(|b| **b > 0).count() > 16,
        "原TAA实际max Reactive必须包含相同粒子覆盖"
    );
    super::super::image::save(label, "rgba16f", &hdr);
    super::super::image::save(label, "rgba", &rgba);
    super::super::image::save(label, "reactive", &reactive);
    super::super::image::save(label, "particles64", &raw);
    receipt.sequence()
}
