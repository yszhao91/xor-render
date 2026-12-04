//! 有界固定变体：4种覆盖表面、Direct/Visible两种边线、按需4×max解析。
use super::super::{ScenePipelines, pipeline};
use wgpu::RenderPipeline;

pub(super) struct ReactiveProgram {
    pub(super) surfaces: [RenderPipeline; 4],
    pub(super) visible_surfaces: Option<[RenderPipeline; 4]>,
    pub(super) edges: [RenderPipeline; 2],
    pub(super) visible_edges: Option<[RenderPipeline; 2]>,
    pub(super) resolve: Option<super::resolve::ReactiveResolve>,
}
impl ReactiveProgram {
    pub(super) fn pipeline_count(&self) -> u32 {
        6 + u32::from(self.visible_edges.is_some()) * 6 + u32::from(self.resolve.is_some())
    }
}
pub(super) fn count(pipelines: &ScenePipelines) -> u32 {
    6 + u32::from(pipelines.visible.is_some()) * 6 + u32::from(pipelines.surface_sample_count() > 1)
}
pub(super) fn source(storage: bool, full: bool, cascades: bool) -> String {
    [
        pipeline::shader_source_with_shadow_mode(storage, full, cascades),
        include_str!("coverage.wgsl").to_owned(),
    ]
    .join("\n")
}
pub(super) fn create(device: &wgpu::Device, pipelines: &ScenePipelines) -> ReactiveProgram {
    create_with_wind(device, pipelines, false)
}
pub(super) fn create_with_wind(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    wind: bool,
) -> ReactiveProgram {
    let base_source = source(
        pipelines.storage_instances,
        pipelines.environment_flavor
            != super::super::environment::EnvironmentPipelineFlavor::LegacyModes,
        pipelines.shadow_cascades,
    );
    let source = if wind {
        super::super::wind::shader::compose(base_source)
    } else {
        base_source
    };
    let wind_layout = wind.then(|| pipeline::bindings::uniform_layout_with_wind(device, true));
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor actual material coverage reactive shader"),
        source: wgpu::ShaderSource::Wgsl(
            crate::canvas_wgpu::scene::alpha_coverage::source::finalize(device, &(source)).into(),
        ),
    });
    let groups = [
        wind_layout.as_ref().unwrap_or(&pipelines.uniform_layout),
        &pipelines.material_layout,
        &pipelines.lighting_layout,
    ];
    let direct = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor reactive direct layout"),
        bind_group_layouts: &groups.map(Some),
        immediate_size: 0,
    });
    let samples = pipelines.surface_sample_count();
    let surfaces = std::array::from_fn(|i| {
        create_raster(
            device,
            &shader,
            &direct,
            ("vs_scene", "fs_reactive_surface"),
            pipeline::raster::primitive(i & 2 != 0, i & 1 != 0),
            samples,
        )
    });
    let edges = create_edges(device, &shader, &direct, false, samples);
    let visible_programs = pipelines.visible.as_ref().map(|_| {
        let visible = super::super::visibility::raster::draw_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor reactive visible edge layout"),
            bind_group_layouts: &[
                Some(groups[0]),
                Some(groups[1]),
                Some(groups[2]),
                Some(&visible),
            ],
            immediate_size: 0,
        });
        let surfaces = std::array::from_fn(|i| {
            create_raster(
                device,
                &shader,
                &layout,
                ("vs_scene_visible", "fs_reactive_surface"),
                pipeline::raster::primitive(i & 2 != 0, i & 1 != 0),
                samples,
            )
        });
        (
            surfaces,
            create_edges(device, &shader, &layout, true, samples),
        )
    });
    let (visible_surfaces, visible_edges) = visible_programs
        .map_or((None, None), |(surfaces, edges)| {
            (Some(surfaces), Some(edges))
        });
    ReactiveProgram {
        surfaces,
        visible_surfaces,
        edges,
        visible_edges,
        resolve: (!wind && samples > 1).then(|| super::resolve::create(device)),
    }
}
fn create_edges(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    visible: bool,
    samples: u32,
) -> [RenderPipeline; 2] {
    ["fs_reactive_edge", "fs_reactive_highlight"].map(|entry| {
        create_raster(
            device,
            shader,
            layout,
            (
                if visible {
                    "vs_scene_visible"
                } else {
                    "vs_scene"
                },
                entry,
            ),
            wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                cull_mode: None,
                ..Default::default()
            },
            samples,
        )
    })
}
fn create_raster(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    entries: (&str, &str),
    primitive: wgpu::PrimitiveState,
    samples: u32,
) -> RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Xor exact coverage reactive raster"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entries.0),
            compilation_options: Default::default(),
            buffers: &pipeline::passes::vertex_buffers(device),
        },
        primitive,
        depth_stencil: Some(pipeline::passes::camera_depth_state(false)),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entries.1),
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
