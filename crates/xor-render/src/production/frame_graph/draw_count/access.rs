//! 导入完整真实容量；Args生产与Count消费必须落在同一个ResourceId上。
use super::{DrawCountGraphLayout, DrawCountGraphSource};
use crate::production::ProductionPass;
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};

#[derive(Default)]
pub(in crate::production::frame_graph) struct CountInputs {
    pub source: Option<DrawCountGraphSource>,
    pub source_args: Option<ResourceId>,
    pub compute_inputs: Vec<(ResourceId, AccessMode)>,
    pub compute_outputs: Vec<(ResourceId, AccessMode)>,
    pub raster: Vec<(ResourceId, AccessMode)>,
}

pub(in crate::production::frame_graph) fn import(
    graph: &mut RenderGraph,
    layout: &DrawCountGraphLayout,
) -> CountInputs {
    if !layout.enabled() {
        return CountInputs::default();
    }
    let source = layout.source.expect("已验证实际Count源");
    let mut create = |role: &str, b: &super::DrawCountGraphBuffer, transient| {
        graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: format!("draw_count_{source:?}_{role}_{}", b.allocation_id),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(b.logical_bytes),
            transient,
        })
    };
    let args = create("source_args", layout.source_args.as_ref().unwrap(), true);
    let roles = [
        "entries", "runs", "scratch", "packed", "counts", "params", "stages",
    ];
    let ids: Vec<_> = layout
        .buffers
        .iter()
        .enumerate()
        .map(|(i, b)| create(roles[i], b, matches!(i, 2..=4)))
        .collect();
    CountInputs {
        source: Some(source),
        source_args: Some(args),
        compute_inputs: [args, ids[0], ids[1], ids[5], ids[6]]
            .into_iter()
            .map(|id| (id, AccessMode::Read))
            .collect(),
        // 内部Scan/Scatter按不同Compute scope读写scratch；图父阶段保守覆盖整个写。
        compute_outputs: [ids[2], ids[3], ids[4]]
            .into_iter()
            .map(|id| (id, AccessMode::Write))
            .collect(),
        raster: vec![(ids[3], AccessMode::Read), (ids[4], AccessMode::Read)],
    }
}

pub(in crate::production::frame_graph) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    inputs: &CountInputs,
) {
    if inputs.source.is_some() {
        super::super::assembly::add_pass(
            graph,
            mapped,
            ProductionPass::GpuDrawCount,
            inputs.compute_inputs.clone(),
            inputs.compute_outputs.clone(),
        );
    }
}
