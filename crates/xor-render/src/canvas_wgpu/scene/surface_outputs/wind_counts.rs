//! 仅独立诊断轮使用。原子写可能改变早深度行为，绝不把此轮耗时送入帧率比较。
//! 计数采用 4096 个分桶减少单地址争用。每桶存身份判断前、通过后两次 u32 计数。
const SIZE: u64 = 4096 * 8;

pub(super) fn entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 14,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(SIZE),
        },
        count: None,
    }
}

pub(super) fn create(device: &wgpu::Device) -> wgpu::Buffer {
    // 与当前帧运动绑定同寿命，wgpu 首次使用前清零，不在帧间共享。
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor visible wind gate counters"),
        size: SIZE,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

#[cfg(debug_assertions)]
pub(super) fn read(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    counts: &wgpu::Buffer,
    frame: u64,
) {
    if !frame.is_multiple_of(32) {
        return;
    }
    let dst = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor visible wind gate readback"),
        size: SIZE,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(counts, 0, &dst, 0, SIZE);
    let mapped = dst.clone();
    encoder.map_buffer_on_submit(&dst, wgpu::MapMode::Read, .., move |result| {
        if let Err(error) = result {
            eprintln!("[WindGate] frame={frame} map_error={error}");
            return;
        }
        let bytes = mapped.slice(..).get_mapped_range();
        let mut sums = [0u64; 2];
        for (index, word) in bytes.as_chunks::<4>().0.iter().enumerate() {
            sums[index % 2] += u64::from(u32::from_ne_bytes(*word));
        }
        drop(bytes);
        mapped.unmap();
        let [tested, material] = sums;
        eprintln!("[WindGate] frame={frame} tested={tested} material={material}");
    });
}
