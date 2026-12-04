//! 三个真实按需PSO；共享原对象/区间/投影算法，不能只创建程序却不用。
use std::num::NonZeroU64;
pub(in crate::canvas_wgpu::scene) struct TerrainPrograms {
    pub(super) layouts: [wgpu::BindGroupLayout; 3],
    pub(super) pipelines: [wgpu::ComputePipeline; 3],
}
impl TerrainPrograms {
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Self {
        let source = source();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor actual terrain GeoMip"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let bindings = [
            &[
                (0, true),
                (1, true),
                (2, true),
                (3, true),
                (4, true),
                (5, true),
                (7, false),
            ][..],
            &[(5, true), (6, true), (7, false)][..],
            &[(5, true), (6, true), (8, false)][..],
        ];
        let layouts = std::array::from_fn(|phase| layout(device, bindings[phase]));
        let names = ["terrain_select", "terrain_relax", "terrain_seams"];
        let pipelines = std::array::from_fn(|phase| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Xor terrain actual phase layout"),
                bind_group_layouts: &[Some(&layouts[phase])],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(names[phase]),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(names[phase]),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        Self { layouts, pipelines }
    }
}
pub(super) fn source() -> String {
    [
        include_str!("../shaders/object_metadata.wgsl"),
        include_str!("../shaders/lod_interval.wgsl"),
        include_str!("../shaders/lod_metric.wgsl"),
        include_str!("../shaders/terrain_common.wgsl"),
        include_str!("../shaders/terrain_select.wgsl"),
        include_str!("../shaders/terrain_relax.wgsl"),
        include_str!("../shaders/terrain_seams.wgsl"),
    ]
    .join("\n")
}
fn layout(device: &wgpu::Device, slots: &[(u32, bool)]) -> wgpu::BindGroupLayout {
    let mut entries = slots
        .iter()
        .map(|&(binding, read_only)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        })
        .collect::<Vec<_>>();
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 9,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: NonZeroU64::new(224),
        },
        count: None,
    });
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor terrain independent acquired bindings"),
        entries: &entries,
    })
}
