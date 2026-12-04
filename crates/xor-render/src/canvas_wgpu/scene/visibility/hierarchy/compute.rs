//! 八 Storage 设备的真实空间遍历/flag 扫描入口；不改线性设备配额。
use crate::canvas_wgpu::initialization::timing::CreationTiming;
pub(in crate::canvas_wgpu::scene::visibility) struct HierarchyCompute {
    pub(in crate::canvas_wgpu::scene::visibility) layout: wgpu::BindGroupLayout,
    pub(in crate::canvas_wgpu::scene::visibility) traverse: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene::visibility) scan_flags: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene::visibility) scan: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene::visibility) scatter: wgpu::ComputePipeline,
    pub(in crate::canvas_wgpu::scene::visibility) arguments: wgpu::ComputePipeline,
}

impl HierarchyCompute {
    pub(in crate::canvas_wgpu::scene::visibility) fn new_with_mode(
        device: &wgpu::Device,
        index_mode: super::super::IndirectIndexMode,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "hierarchy",
            "layout_factory",
            "bindings",
            || super::super::compute::binding_layout(device, true),
        );
        let pipeline_layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "hierarchy",
            "layout_factory",
            "pipeline_layout",
            || {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Xor spatial visibility layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                })
            },
        );
        let source = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "hierarchy",
            "cpu_source",
            "source",
            || super::super::shader_source::source(true),
        );
        let shader = CreationTiming::factory(
            timing.as_deref_mut(),
            "visibility",
            "hierarchy",
            "shader_module_api",
            "module",
            || {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor spatial hierarchy traversal and stable flags scan"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                })
            },
        );
        let pipeline = |entry: &'static str, timing: Option<&mut CreationTiming>| {
            CreationTiming::factory(
                timing,
                "visibility",
                "hierarchy",
                "compute_factory",
                entry,
                || {
                    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                        label: Some(entry),
                        layout: Some(&pipeline_layout),
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: if entry == "write_arguments" {
                                index_mode.constants()
                            } else {
                                &[]
                            },
                            ..Default::default()
                        },
                        cache: None,
                    })
                },
            )
        };
        Self {
            traverse: pipeline("traverse_hierarchy", timing.as_deref_mut()),
            scan_flags: pipeline("scan_flags", timing.as_deref_mut()),
            scan: pipeline("scan_levels", timing.as_deref_mut()),
            scatter: pipeline("scatter_visible", timing.as_deref_mut()),
            arguments: pipeline("write_arguments", timing),
            layout,
        }
    }
}
