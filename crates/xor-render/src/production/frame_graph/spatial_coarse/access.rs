//! 实际GpuVisibility内部Copy和Traverse的同版范围；阴影/LOD不消费camera root列表。
use super::super::{assembly::add_pass, ProductionGraphError, ProductionPass as P};
use super::*;
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, P)>,
    layout: &SpatialCoarseGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, P)>), ProductionGraphError> {
    if !layout.enabled() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let source = layout.source.unwrap();
    let frame = layout.frame.unwrap();
    let resource = |name: String, size| ResourceDesc {
        id: ResourceId(0),
        name,
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(size),
        transient: false,
    };
    let src = graph.create_resource(resource(
        format!(
            "spatial_tree_visibility_allocation_{}_copy_ranges_0_24_28_{}",
            source.allocation_id,
            source.logical_bytes - 28
        ),
        source.logical_bytes,
    ));
    let dst = graph.create_resource(resource(
        format!(
            "spatial_frame_visibility_allocation_{}_storage_range_0_{}_tasks_at_{}",
            frame.allocation_id, frame.logical_bytes, source.logical_bytes
        ),
        frame.logical_bytes,
    ));
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let mut out = vec![];
    let mut found = false;
    for p in passes {
        let k = mapped
            .iter()
            .find_map(|(id, k)| (*id == p.id).then_some(*k))
            .ok_or(ProductionGraphError::UnknownPass(p.id))?;
        let mut reads = p
            .inputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        let mut writes = p
            .outputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        if k == P::GpuVisibility {
            found = true;
            reads.push((src, A::Read));
            writes.push((dst, A::ReadWrite));
        }
        add_pass(&mut graph, &mut out, k, reads, writes);
    }
    if !found {
        return Err(ProductionGraphError::InvalidGraph(
            "root任务没有实际GpuVisibility pass".into(),
        ));
    }
    Ok((graph, out))
}
