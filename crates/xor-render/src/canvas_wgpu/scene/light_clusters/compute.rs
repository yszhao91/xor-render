//! 可移植 Storage atomicOr 建立候选目录，编码顺序由帧图明确串联。
use super::{ClusterView, plan::PARAM_BYTES};
use crate::canvas_wgpu::initialization::timing::CreationTiming;

pub(in crate::canvas_wgpu::scene) struct LightClusters {
    pub(super) layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl LightClusters {
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Self {
        Self::new_profiled(device, None)
    }

    /// 原入口保留；同一实现只借可选构造探针，不拥有第二时钟。
    pub(in crate::canvas_wgpu::scene) fn new_profiled(
        device: &wgpu::Device,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let entries = [
            entry(
                0,
                wgpu::BufferBindingType::Storage { read_only: true },
                Some(64),
            ),
            entry(
                1,
                wgpu::BufferBindingType::Storage { read_only: false },
                Some(4),
            ),
            entry(2, wgpu::BufferBindingType::Uniform, Some(PARAM_BYTES)),
        ];
        let layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "local_lighting",
            "light_clusters",
            "layout_factory",
            "bindings",
            || {
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("Xor local light tile compute bindings"),
                    entries: &entries,
                })
            },
        );
        let pipeline_layout = CreationTiming::factory(
            timing.as_deref_mut(),
            "local_lighting",
            "light_clusters",
            "layout_factory",
            "pipeline_layout",
            || {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Xor local light tile compute layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                })
            },
        );
        let source = CreationTiming::factory(
            timing.as_deref_mut(),
            "local_lighting",
            "light_clusters",
            "cpu_source",
            "source",
            shader_source,
        );
        let shader = CreationTiming::factory(
            timing.as_deref_mut(),
            "local_lighting",
            "light_clusters",
            "shader_module_api",
            "module",
            || {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("Xor local light conservative projected coverage"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                })
            },
        );
        let pipeline = CreationTiming::factory(
            timing,
            "local_lighting",
            "light_clusters",
            "compute_factory",
            "build_light_tiles",
            || {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("Xor local light tiled Forward+"),
                    layout: Some(&pipeline_layout),
                    module: &shader,
                    entry_point: Some("build_light_tiles"),
                    compilation_options: Default::default(),
                    cache: None,
                })
            },
        );
        Self { layout, pipeline }
    }

    /// 每次实际编码先清零再建立目录，不假设前一个未来帧已经提交。
    /// 同视口缓冲顺序复用，完整参数copy和清零都在所属编码器，取消不会污染下一帧。
    pub(in crate::canvas_wgpu::scene) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &ClusterView,
    ) {
        encoder.clear_buffer(&view.mask, 0, None);
        if view.plan.light_count == 0 {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor build conservative local light tile directory"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &view.compute_binding, &[]);
        pass.dispatch_workgroups(view.plan.dispatch[0], view.plan.dispatch[1], 1);
    }
}

pub(super) fn shader_source() -> String {
    format!(
        "{}\n{}\n{}",
        include_str!("../shaders/light_layout.wgsl"),
        include_str!("depth.wgsl"),
        include_str!("../shaders/cluster_build.wgsl")
    )
}

fn entry(
    binding: u32,
    ty: wgpu::BufferBindingType,
    minimum: Option<u64>,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: minimum.and_then(std::num::NonZeroU64::new),
        },
        count: None,
    }
}
