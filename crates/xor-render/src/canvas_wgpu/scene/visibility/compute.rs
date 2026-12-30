//! 剔除与局部扫描、逐级块和扫描、有序散射及独立参数生成的实际 Compute 管线。
use crate::canvas_wgpu::initialization::timing::CreationTiming;
pub(in crate::canvas_wgpu::scene) struct VisibilityCompute {
    pub(super) fuse_small: bool,
    pub(in crate::canvas_wgpu::scene) layout: wgpu::BindGroupLayout,
    pub(in crate::canvas_wgpu::scene) scatter: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene) scan: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene) cull: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene) arguments: wgpu::ComputePipeline,
}

impl VisibilityCompute {
    pub(in crate::canvas_wgpu::scene) fn new_with_mode(
        device: &wgpu::Device,
        index_mode: super::IndirectIndexMode,
        timing: Option<&mut CreationTiming>,
    ) -> Self {
        Self::create(device, index_mode, false, timing)
    }

    /// 相同扫描数学但独立Shadow政策、参数和输出；不复用主图选集。
    pub(in crate::canvas_wgpu::scene) fn new_shadow(
        device: &wgpu::Device,
        index_mode: super::IndirectIndexMode,
    ) -> Self {
        Self::create(device, index_mode, true, None)
    }

    fn create(
        device: &wgpu::Device,
        index_mode: super::IndirectIndexMode,
        shadow: bool,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        // 仅常规线性主图共享原剔除 PSO。阴影、层级、Hi-Z 继续用原阶段合同。
        let fuse_small = !shadow
            && !(cfg!(debug_assertions)
                && std::env::var_os("XOR_RENDER_SPLIT_SMALL").is_some_and(|v| v == "1"));
        let layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "linear",
            "layout_factory",
            "bindings",
            || binding_layout(device, false),
        );
        let pipeline_layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "linear",
            "layout_factory",
            "pipeline_layout",
            || {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Xor visibility compute layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                })
            },
        );
        let source = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "linear",
            "cpu_source",
            "source",
            || super::shader_source::source(false),
        );
        let shader = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "linear",
            "shader_module_api",
            "module",
            || {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor GPU frustum culling shader"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                })
            },
        );
        let pipeline = |entry: &'static str, timing: Option<&mut CreationTiming>| {
            CreationTiming::factory(
                timing,
                "visibility",
                "linear",
                "compute_factory",
                entry,
                || {
                    let mut constants = vec![("SHADOW_CASTERS", if shadow { 1.0 } else { 0.0 })];
                    if entry == "cull_scan" {
                        constants.push(("FUSE_SMALL", f64::from(u8::from(fuse_small))));
                    }
                    if entry == "write_arguments" || (entry == "cull_scan" && fuse_small) {
                        constants.extend_from_slice(index_mode.constants());
                    }
                    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                        label: Some(entry),
                        layout: Some(&pipeline_layout),
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            // 融合入口也生成参数，必须携带同一 first_instance 模式。
                            constants: &constants,
                            ..Default::default()
                        },
                        cache: None,
                    })
                },
            )
        };
        Self {
            fuse_small,
            scatter: pipeline("scatter_visible", timing.as_deref_mut()),
            scan: pipeline("scan_levels", timing.as_deref_mut()),
            cull: pipeline("cull_scan", timing.as_deref_mut()),
            arguments: pipeline("write_arguments", timing),
            layout,
        }
    }
}

/// 空间路径显式增加第八个 Storage；线性布局保持七个的设备降级合同。
pub(in crate::canvas_wgpu::scene) fn binding_layout(
    device: &wgpu::Device,
    spatial: bool,
) -> wgpu::BindGroupLayout {
    let mut entries = Vec::new();
    for binding in 0..7 {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage {
                    read_only: binding < 4,
                },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
    }
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 7,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: std::num::NonZeroU64::new(176),
        },
        count: None,
    });
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 8,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: std::num::NonZeroU64::new(16),
        },
        count: None,
    });
    if spatial {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 9,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor visibility compute bindings"),
        entries: &entries,
    })
}
