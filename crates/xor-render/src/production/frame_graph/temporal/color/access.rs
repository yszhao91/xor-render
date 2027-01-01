//! 新增资源全部由真实票据导入；late旧快照来源仅在提交Prelude出现。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionPass};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
mod postconditions;
pub(in crate::production::frame_graph) use postconditions::validate_postconditions;

#[derive(Default)]
pub(in crate::production::frame_graph) struct ImportedColor {
    input: Vec<ResourceId>,
    pub(in crate::production::frame_graph) candidate: Vec<ResourceId>,
    uniform: Option<ResourceId>,
    transport: Option<[ResourceId; 2]>,
    reactive_source: Option<ResourceId>,
    reactive: Option<ResourceId>,
}
impl ImportedColor {
    pub(in crate::production::frame_graph) fn cloud_target(&self) -> ResourceId {
        self.transport
            .map_or_else(|| self.candidate[0], |pair| pair[1])
    }

    pub(in crate::production::frame_graph) fn cloud_inputs(&self) -> Vec<(ResourceId, AccessMode)> {
        match self.transport {
            Some([old, _]) => vec![
                (old, AccessMode::Read),
                (self.uniform.expect("云历史需要时序参数"), AccessMode::Read),
            ],
            None => vec![],
        }
    }
}

#[derive(Default)]
pub(in crate::production::frame_graph) struct ColorCapture {
    pub inputs: Vec<(ResourceId, AccessMode)>,
    pub outputs: Vec<(ResourceId, AccessMode)>,
}
pub(in crate::production::frame_graph) fn import(
    graph: &mut RenderGraph,
    layout: &TemporalColorGraphLayout,
    sources: Option<TemporalColorGraphSources>,
) -> ImportedColor {
    if !layout.enabled() {
        return ImportedColor::default();
    }
    let texture =
        |graph: &mut RenderGraph, role: &str, desc: TemporalColorGraphTexture, transient| {
            graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("temporal_color_{role}_{}", desc.allocation_id),
                resource_type: ResourceType::Texture,
                width: Some(desc.extent[0]),
                height: Some(desc.extent[1]),
                size: Some(desc.logical_bytes),
                transient,
            })
        };
    let input = ["input_color", "input_depth", "input_id", "input_reactive"]
        .into_iter()
        .zip(layout.inputs())
        .map(|(r, d)| texture(graph, r, *d, false))
        .collect();
    let candidate = [
        "candidate_color",
        "candidate_depth",
        "candidate_id",
        "candidate_reactive",
    ]
    .into_iter()
    .zip(layout.candidates())
    .map(|(r, d)| texture(graph, r, *d, true))
    .collect();
    let u = layout.uniform().expect("获准enabled颜色参数");
    let uniform = Some(graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: format!("temporal_color_uniform_{}", u.allocation_id),
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(u.logical_bytes),
        transient: false,
    }));
    let sources = sources.expect("enabled对应真实主附件");
    let reactive = Some(aux_texture(
        graph,
        "reactive",
        sources.reactive,
        sources.extent,
    ));
    let reactive_source = sources
        .reactive_source
        .map(|d| aux_texture(graph, "reactive_source", d, sources.extent));
    ImportedColor {
        transport: layout.transport.map(|[a, b]| {
            [
                texture(graph, "cloud_input", a, false),
                texture(graph, "cloud_output", b, false),
            ]
        }),
        input,
        candidate,
        uniform,
        reactive_source,
        reactive,
    }
}
fn aux_texture(
    graph: &mut RenderGraph,
    role: &str,
    desc: fg::AuxiliaryGraphTexture,
    extent: [u32; 2],
) -> ResourceId {
    graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: format!("temporal_color_{role}_{}", desc.allocation_id),
        resource_type: ResourceType::Texture,
        width: Some(extent[0]),
        height: Some(extent[1]),
        size: Some(desc.logical_bytes),
        transient: true,
    })
}

/// 真实Surface解析结果复用同一ResourceId，不额外导入一个相似目录。
fn resolved(
    graph: &RenderGraph,
    auxiliary: &fg::AuxiliaryGraphLayout,
    role: fg::AuxiliaryGraphRole,
) -> ResourceId {
    let access = auxiliary
        .accesses()
        .iter()
        .find(|a| a.role == role)
        .expect("TAA有效请求已包含真实解析附件");
    let name = fg::auxiliary::access::resource_name(access);
    graph
        .resources()
        .find(|r| r.name == name)
        .expect("辅助解析已入同图")
        .id
}

/// 返回唯一后处理颜色来源；非TAA/CAD有效view也在此Pass逐view直通当前HDR。
pub(in crate::production::frame_graph) fn attach_resolve(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    auxiliary: &fg::AuxiliaryGraphLayout,
    imported: &ImportedColor,
    attachments: &fg::resources::Attachments,
    mut reactive_inputs: Vec<(ResourceId, AccessMode)>,
    ssil: bool,
) -> Option<ResourceId> {
    let reactive = imported.reactive?;
    reactive_inputs.push((attachments.depth, AccessMode::Read));
    let source = imported.reactive_source.unwrap_or(reactive);
    // Blend/工具沿原几何、材质和Scene参数读取，深度只测试不改写。
    fg::assembly::add_pass(
        graph,
        mapped,
        ProductionPass::TemporalReactive,
        reactive_inputs,
        vec![(source, AccessMode::Write)],
    );
    if imported.reactive_source.is_some() {
        fg::assembly::add_pass(
            graph,
            mapped,
            ProductionPass::TemporalReactiveResolve,
            vec![(source, AccessMode::Read)],
            vec![(reactive, AccessMode::Write)],
        );
    }
    let mut inputs = vec![
        (attachments.hdr, AccessMode::Read),
        (reactive, AccessMode::Read),
    ];
    for role in [
        fg::AuxiliaryGraphRole::Depth,
        fg::AuxiliaryGraphRole::ObjectId,
        fg::AuxiliaryGraphRole::MotionVectors,
        fg::AuxiliaryGraphRole::PredictedPreviousDepth,
    ] {
        inputs.push((resolved(graph, auxiliary, role), AccessMode::Read));
    }
    if ssil {
        inputs.push((
            resolved(graph, auxiliary, fg::AuxiliaryGraphRole::NormalRoughness),
            AccessMode::Read,
        ));
    }
    inputs.extend(imported.input.iter().map(|id| (*id, AccessMode::Read)));
    inputs.push((imported.uniform.expect("颜色参数"), AccessMode::Read));
    // Sky方向同原Scene576，不为全屏重建另一个camera authority。
    if let Some(scene) = graph
        .resources()
        .find(|r| r.name == "surface_view_uniforms")
        .map(|r| r.id)
    {
        inputs.push((scene, AccessMode::Read));
    }
    let output = imported.candidate[0];
    fg::assembly::add_pass(
        graph,
        mapped,
        ProductionPass::TemporalAa,
        inputs,
        vec![(output, AccessMode::Write)],
    );
    Some(output)
}

/// 只在原末尾捕获阶段复制当前解析depth/ID/Reactive；不把当前深度冒充predicted旧深度。
pub(in crate::production::frame_graph) fn capture(
    graph: &RenderGraph,
    auxiliary: &fg::AuxiliaryGraphLayout,
    imported: &ImportedColor,
) -> ColorCapture {
    if imported.candidate.is_empty() {
        return ColorCapture::default();
    }
    ColorCapture {
        inputs: [
            fg::AuxiliaryGraphRole::Depth,
            fg::AuxiliaryGraphRole::ObjectId,
        ]
        .into_iter()
        .map(|r| (resolved(graph, auxiliary, r), AccessMode::Read))
        .chain(imported.reactive.map(|id| (id, AccessMode::Read)))
        .collect(),
        outputs: imported.candidate[1..]
            .iter()
            .map(|id| (*id, AccessMode::Write))
            .collect(),
    }
}
