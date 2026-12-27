//! 可见组的固定管线。设备生命周期创建一次，场景变动只替换目录和绑定。
use std::num::NonZeroU64;
#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct Kernel {
    pub(in crate::canvas_wgpu::scene) span: wgpu::BindGroupLayout,
    pub(super) gather: wgpu::ComputePipeline,
}
impl Kernel {
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Self {
        let span = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor wind triangle span"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 15,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(16),
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor wind visibility compaction"),
            source: wgpu::ShaderSource::Wgsl(include_str!("compact.wgsl").into()),
        });
        let gather = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Xor unique visible wind groups"),
            layout: None,
            module: &shader,
            entry_point: Some("gather"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { span, gather }
    }
}
