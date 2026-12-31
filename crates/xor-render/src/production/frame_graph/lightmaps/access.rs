//! 扩展原共同图；上传仍原SceneUpload，不执行第二次Copy或增加假的GI Pass。
use super::*;
use crate::production::frame_graph::{assembly::add_pass, ProductionPass as K};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, K)>,
    layout: &LightmapGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, K)>), ProductionGraphError> {
    if layout.samples.is_empty() && layout.writes.is_empty() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let mut allocations = std::collections::HashMap::new();
    let mut id = |g: &mut RenderGraph, t: &LightmapGraphTexture| {
        *allocations.entry(t.allocation_id).or_insert_with(|| {
            g.create_resource(ResourceDesc {
                id: ResourceId(0),
                name: format!("static_lightmap_rgba16f_allocation_{}", t.allocation_id),
                resource_type: ResourceType::Texture,
                width: Some(t.extent[0]),
                height: Some(t.extent[1]),
                size: Some(t.logical_bytes),
                transient: false,
            })
        })
    };
    let writes = layout
        .writes
        .iter()
        .map(|t| (id(&mut graph, t), AccessMode::Write))
        .collect::<Vec<_>>();
    let samples = layout
        .samples
        .iter()
        .map(|t| (id(&mut graph, t), AccessMode::Read))
        .collect::<Vec<_>>();
    let mut out = Vec::new();
    if !writes.is_empty() && !mapped.iter().any(|(_, k)| *k == K::SceneUpload) {
        add_pass(&mut graph, &mut out, K::SceneUpload, vec![], writes.clone());
    }
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    for p in passes {
        let kind = mapped
            .iter()
            .find_map(|(i, k)| (*i == p.id).then_some(*k))
            .ok_or(ProductionGraphError::UnknownPass(p.id))?;
        let mut reads = p
            .inputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        let mut outputs = p
            .outputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        if matches!(
            kind,
            K::HdrForward | K::GlassForward | K::HdrCoverageTransparent
        ) {
            reads.extend(samples.iter().copied());
        }
        if kind == K::SceneUpload {
            outputs.extend(writes.iter().copied());
        }
        add_pass(&mut graph, &mut out, kind, reads, outputs);
    }
    Ok((graph, out))
}
