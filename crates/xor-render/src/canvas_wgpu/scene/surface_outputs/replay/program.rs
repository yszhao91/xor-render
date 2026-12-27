//! 可见组的固定管线。设备生命周期创建一次，场景变动只替换目录和绑定。
use std::num::NonZeroU64;
#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct Kernel {
    pub(in crate::canvas_wgpu::scene) span: wgpu::BindGroupLayout,
    pub(in crate::canvas_wgpu::scene) emit: Option<wgpu::ComputePipeline>,
    pub(super) gather: wgpu::ComputePipeline,
}
impl Kernel {
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device, spans: bool) -> Self {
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
        // 两次派发共用同一绑定，第二次只消费第一遍填好的位集。
        let storage = |read_only| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let bindings = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor wind reduction"),
            entries: &[
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                storage(true),
                storage(false),
                storage(false),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, ty)| wgpu::BindGroupLayoutEntry {
                binding: i as u32,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty,
                count: None,
            })
            .collect::<Vec<_>>(),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor wind reduction"),
            bind_group_layouts: &[Some(&bindings)],
            immediate_size: 0,
        });
        let build = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Xor unique visible wind groups"),
                layout: Some(&layout),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            span,
            gather: build(if spans { "mark" } else { "gather" }),
            emit: spans.then(|| build("emit")),
        }
    }
}
