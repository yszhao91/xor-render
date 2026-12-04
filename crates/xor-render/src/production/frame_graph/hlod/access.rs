//! 构图时以角色和同域真实票据标明全prefix/尾区；Shadow不消费camera cut。
use super::super::{assembly::add_pass, ProductionGraphError, ProductionPass as P};
use super::*;
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, P)>,
    layout: &HlodGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, P)>), ProductionGraphError> {
    if !layout.enabled() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for resource in resources {
        ids.insert(resource.id, graph.create_resource(resource));
    }
    let mut consumers = [None, None];
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    for (route, value) in layout.buffers.iter().enumerate() {
        let Some(value) = value else {
            continue;
        };
        let domain = if route == 0 { "visibility" } else { "mesh_lod" };
        let desc = |name: String, size| ResourceDesc {
            id: ResourceId(0),
            name,
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(size),
            transient: false,
        };
        let source = graph.create_resource(desc(
            format!(
                "hlod_{domain}_source_{}_copy_0_{}",
                value.source_allocation_id, value.source_bytes
            ),
            value.source_bytes,
        ));
        let frame = graph.create_resource(desc(
            format!(
                "hlod_{domain}_frame_{}_prefix_0_{}_cut_at_{}_storage_0_{}",
                value.frame_allocation_id,
                value.source_bytes,
                value.source_bytes,
                value.frame_bytes
            ),
            value.frame_bytes,
        ));
        reads.push((source, A::Read));
        writes.push((frame, A::Write));
        consumers[route] = Some(frame);
    }
    let mut out = Vec::new();
    add_pass(&mut graph, &mut out, P::HlodCutUpload, reads, writes);
    let mut found = [false, false];
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    for pass in passes {
        let kind = mapped
            .iter()
            .find_map(|(id, kind)| (*id == pass.id).then_some(*kind))
            .ok_or(ProductionGraphError::UnknownPass(pass.id))?;
        let mut reads = pass
            .inputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        for (route, consumer) in [P::GpuVisibility, P::GpuMeshLod].into_iter().enumerate() {
            if kind == consumer {
                if let Some(frame) = consumers[route] {
                    reads.push((frame, A::Read));
                    found[route] = true;
                }
            }
        }
        add_pass(
            &mut graph,
            &mut out,
            kind,
            reads,
            pass.outputs.iter().map(|(r, a)| (ids[r], *a)).collect(),
        );
    }
    if consumers
        .iter()
        .enumerate()
        .any(|(i, v)| v.is_some() && !found[i])
    {
        return Err(ProductionGraphError::InvalidGraph(
            "HLOD cut没有实际GPU可见消费者".into(),
        ));
    }
    Ok((graph, out))
}
