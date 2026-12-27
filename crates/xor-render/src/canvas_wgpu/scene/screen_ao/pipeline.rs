//! 两个真实全屏PSO；无sampler，全部读取原同版Surface最近样本。
use std::num::NonZeroU64;
pub(super) struct ScreenAoProgram {
    pub(super) gather_layout: wgpu::BindGroupLayout,
    pub(super) filter_layout: wgpu::BindGroupLayout,
    pub(super) gather: wgpu::RenderPipeline,
    pub(super) filter: wgpu::RenderPipeline,
}
impl ScreenAoProgram {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor finite SSAO and bilateral filter"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        });
        let gather_layout = layout(device, false);
        let filter_layout = layout(device, true);
        let gather = pipeline(device, &shader, &gather_layout, "fs_ao");
        let filter = pipeline(device, &shader, &filter_layout, "fs_ao_filter");
        Self {
            gather_layout,
            filter_layout,
            gather,
            filter,
        }
    }
}
fn layout(device: &wgpu::Device, filter: bool) -> wgpu::BindGroupLayout {
    let mut entries = vec![];
    for binding in 0..if filter { 3 } else { 2 } {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
            },
            count: None,
        });
    }
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 3,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(160),
        },
        count: None,
    });
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor SSAO actual inputs"),
        entries: &entries,
    })
}
fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    group: &wgpu::BindGroupLayout,
    entry: &str,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor SSAO pipeline layout"),
        bind_group_layouts: &[Some(group)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_ao"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// 编译时展开定长序列。保留原 32 个黄金角位置与逐行 25 个滤波权重的累加顺序，
/// 让驱动可把独立的深度、法线加载交错发射，避免逐像素求三角函数和空间权重。
pub(super) fn shader() -> String {
    use std::fmt::Write;
    let mut gather = String::new();
    for i in 0..32 {
        writeln!(
            gather,
            "    obscurance += gather_tap(pixel,p,n,disk,radius,{i}u);"
        )
        .unwrap();
    }
    let mut filter = String::new();
    for y in -2..=2 {
        for x in -2..=2 {
            if x == 0 && y == 0 {
                filter.push_str("    sum += filter_center(pixel,n);\n");
                continue;
            }
            writeln!(
                filter,
                "    sum += filter_tap(pixel,p,n,vec2<i32>({x},{y}));"
            )
            .unwrap();
        }
    }
    include_str!("screen_ao.wgsl")
        .replace("    // XOR_GATHER_TAPS", &gather)
        .replace("    // XOR_FILTER_TAPS", &filter)
}
