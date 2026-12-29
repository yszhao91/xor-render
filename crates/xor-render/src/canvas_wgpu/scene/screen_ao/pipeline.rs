//! 两个真实全屏PSO；无sampler，全部读取原同版Surface最近样本。
use std::num::NonZeroU64;
pub(super) struct ScreenAoProgram {
    pub(super) gather_layout: wgpu::BindGroupLayout,
    pub(super) filter_layout: wgpu::BindGroupLayout,
    pub(super) gather: wgpu::RenderPipeline,
    pub(super) filter: wgpu::RenderPipeline,
    pub(super) tile: Option<super::tile::Tile>,
}
impl ScreenAoProgram {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor finite SSAO and bilateral filter"),
            source: wgpu::ShaderSource::Wgsl(
                if std::env::var("XOR_RENDER_SPLIT_LIGHT").as_deref() == Ok("lean-frame") {
                    depth_first().into()
                } else {
                    shader().into()
                },
            ),
        });
        let gather_layout = layout(device, false, false);
        let filter_layout = layout(device, true, false);
        let gather = pipeline(device, &shader, &gather_layout, "fs_ao");
        let filter = pipeline(device, &shader, &filter_layout, "fs_ao_filter");
        Self {
            gather_layout,
            filter_layout,
            tile: super::tile::enabled()
                .then(|| super::tile::Tile::new(device, layout(device, true, true))),
            gather,
            filter,
        }
    }
}
fn layout(device: &wgpu::Device, filter: bool, tile: bool) -> wgpu::BindGroupLayout {
    let visibility = if tile {
        wgpu::ShaderStages::COMPUTE
    } else {
        wgpu::ShaderStages::FRAGMENT
    };
    let mut entries = vec![];
    for binding in 0..if filter { 3 } else { 2 } {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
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
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(160),
        },
        count: None,
    });
    if tile {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(4),
            },
            count: None,
        });
    }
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

/// 同次反向 Z 解析只有有效获胜面会写正深度。零仍可能是实际远截面，必须读法线。
/// 滤波的五个行列共用裁剪、越界判定和 UV，投影乘法与权重顺序保持不变。
fn depth_first() -> String {
    use std::fmt::Write;
    let src = shader().replace("\r\n", "\n");
    let (head, tail) = src
        .split_once("    let valid = all(at==qpixel) & covered(normal_at(at));")
        .unwrap();
    let (_, tail) = tail.split_once("    let q = world(").unwrap();
    let mut src = format!(
        "{head}    let depth = textureLoad(surface_depth,at,0).x;
    let valid = all(at==qpixel) & (depth>0.0 || covered(normal_at(at)));
    let q = world({tail}"
    );
    let mut axes = String::new();
    for i in 0..5 {
        writeln!(
            axes,
            "    let axis{i}=filter_axis(pixel+vec2<i32>({}));",
            i - 2
        )
        .unwrap();
    }
    for y in 0..5 {
        for x in 0..5 {
            let delta = format!("vec2<i32>({},{})", x - 2, y - 2);
            src = src.replace(
                &format!("filter_tap(pixel,p,n,{delta})"),
                &format!("filter_tap(axis{x},axis{y},p,n,{delta})"),
            );
        }
    }
    let src = src.replace(
        "    var sum = vec2<f32>(0.0);",
        &format!("{axes}    var sum = vec2<f32>(0.0);"),
    );
    let (head, tail) = src.split_once("fn filter_tap(").unwrap();
    let (_, tail) = tail.split_once("    let planar=").unwrap();
    format!("{head}{}\n    let planar={tail}", include_str!("axis.wgsl"))
}

#[test]
fn depth_first_keeps_reverse_far_and_all_filter_weights() {
    let src = depth_first();
    assert_eq!(src.matches("filter_tap(axis").count(), 24);
    assert_eq!(src.matches("obscurance += gather_tap(").count(), 32);
    assert!(src.contains("depth>0.0 || covered(normal_at(at))"));
    assert!(src.contains("filter_tap(axis4,axis0,p,n,vec2<i32>(2,-2))"));
    let module = wgpu::naga::front::wgsl::parse_str(&src)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
}
