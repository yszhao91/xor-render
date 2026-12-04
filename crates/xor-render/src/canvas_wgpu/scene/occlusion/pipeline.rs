//! 管线仅在获准实际渲染后装配；不产生历史proof、查询或剔除分支。
mod depth;
mod layouts;

pub(in crate::canvas_wgpu::scene) struct ScenePipelineInputs<'a> {
    /// 必须是接入shared_position和seed入口后的同一生产SceneShader。
    pub(in crate::canvas_wgpu::scene) shader: &'a wgpu::ShaderModule,
    pub(in crate::canvas_wgpu::scene) scene_layout: &'a wgpu::BindGroupLayout,
}

pub(super) struct ProducerPipelines {
    pub(super) select_layout: wgpu::BindGroupLayout,
    pub(super) draw_layout: wgpu::BindGroupLayout,
    pub(super) base_layout: wgpu::BindGroupLayout,
    pub(super) reduce_layout: wgpu::BindGroupLayout,
    pub(super) initialize: wgpu::ComputePipeline,
    pub(super) select: wgpu::ComputePipeline,
    pub(super) finalize: wgpu::ComputePipeline,
    pub(super) base: wgpu::ComputePipeline,
    pub(super) reduce: wgpu::ComputePipeline,
    pub(super) depth: [wgpu::RenderPipeline; 4],
}

/// 暂存完整M1程序；外层只能移交候选，不能拆出或拼接其中的实际管线。
pub(in crate::canvas_wgpu::scene) struct OcclusionProgramStage(pub(super) ProducerPipelines);

impl ProducerPipelines {
    pub(super) fn new(device: &wgpu::Device, scene: ScenePipelineInputs<'_>) -> Self {
        let select_layout = layouts::selection(device);
        let draw_layout = layouts::draw(device);
        let base_layout = layouts::pyramid(device, true);
        let reduce_layout = layouts::pyramid(device, false);
        let selection_source = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("HZB真实Opaque选择"),
            source: wgpu::ShaderSource::Wgsl(super::shader_source::selection().into()),
        });
        let initialize = compute(device, &select_layout, &selection_source, "initialize");
        let select = compute(device, &select_layout, &selection_source, "select_seeds");
        let finalize = compute(device, &select_layout, &selection_source, "finalize_counts");
        let shader = |source: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("HZB Reverse-Z NPOT min"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let base = compute(
            device,
            &base_layout,
            &shader(include_str!("shaders/hzb_base.wgsl")),
            "main",
        );
        let reduce = compute(
            device,
            &reduce_layout,
            &shader(include_str!("shaders/hzb_reduce.wgsl")),
            "main",
        );
        let depth = depth::pipelines(device, scene, &draw_layout);
        Self {
            select_layout,
            draw_layout,
            base_layout,
            reduce_layout,
            initialize,
            select,
            finalize,
            base,
            reduce,
            depth,
        }
    }
}

fn compute(
    device: &wgpu::Device,
    group: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    entry: &str,
) -> wgpu::ComputePipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("HZB单阶段布局"),
        bind_group_layouts: &[Some(group)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        module: shader,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}
