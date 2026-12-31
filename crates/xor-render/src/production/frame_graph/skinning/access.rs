//! 当前输出替换原几何页读取，Compute写先于所有真实光栅消费者。
use super::*;
use crate::production::frame_graph::{
    assembly::add_pass, ProductionGraphError, ProductionPass as K,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, K)>,
    layout: &SkinningGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, K)>), ProductionGraphError> {
    if layout.pages.is_empty() && layout.jobs.is_empty() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut outputs = Vec::new();
    let mut inputs = Vec::new();
    let mut previous = Vec::new();
    let mut cache = std::collections::HashMap::new();
    let mut descriptors = old.resources().cloned().collect::<Vec<_>>();
    descriptors.sort_by_key(|r| r.id.0);
    for mut r in descriptors {
        let id = r.id;
        if let Some(p) = layout
            .pages
            .iter()
            .find(|p| r.name == format!("scene_geometry_page_{}_vertices", p.slot))
        {
            r.name = format!(
                "skin_geometry_vertices_allocation_{}_range_0_{}",
                p.vertices.allocation_id, p.vertices.logical_bytes
            );
            r.size = Some(p.vertices.logical_bytes);
            r.transient = layout.jobs.iter().any(|j| j.page == p.slot);
            let resource = graph.create_resource(r);
            ids.insert(id, resource);
            if layout.jobs.iter().any(|j| j.page == p.slot) {
                outputs.push((resource, AccessMode::Write));
            }
        } else {
            ids.insert(id, graph.create_resource(r));
        }
    }
    for p in &layout.pages {
        let write = layout.jobs.iter().any(|j| j.page == p.slot);
        let position = resource(
            &mut graph,
            &mut cache,
            "current_positions",
            p.positions,
            write,
        );
        if write {
            outputs.push((position, AccessMode::Write));
            inputs.push((
                resource(&mut graph, &mut cache, "rest_vertices", p.rest, false),
                AccessMode::Read,
            ));
            if let Some(seed) = p.seed {
                for (role, b) in ["seed_vertices", "seed_positions"].into_iter().zip(seed) {
                    inputs.push((
                        resource(&mut graph, &mut cache, role, b, false),
                        AccessMode::Read,
                    ));
                }
            }
        }
        if let Some(b) = p.previous {
            previous.push((
                resource(&mut graph, &mut cache, "private_previous", b, false),
                AccessMode::Read,
            ));
        }
    }
    for j in &layout.jobs {
        if let Some(b) = j.morph {
            inputs.push((
                resource(&mut graph, &mut cache, "morph_deltas", b, false),
                AccessMode::Read,
            ));
        }
        for (role, b) in [
            ("rows", j.rows),
            ("palette", j.palette),
            ("dispatch", j.params),
        ] {
            inputs.push((
                resource(&mut graph, &mut cache, role, b, false),
                AccessMode::Read,
            ));
        }
    }
    let mut seen_inputs = std::collections::HashSet::new();
    inputs.retain(|(id, _)| seen_inputs.insert(*id));
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let mut out = Vec::new();
    if !layout.jobs.is_empty() {
        add_pass(&mut graph, &mut out, K::Skinning, inputs, outputs);
    }
    for p in passes {
        let kind = mapped
            .iter()
            .find_map(|(id, k)| (*id == p.id).then_some(*k))
            .ok_or(ProductionGraphError::UnknownPass(p.id))?;
        let mut reads = p
            .inputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        if kind == K::ScreenSurface {
            reads.extend_from_slice(&previous);
        }
        add_pass(
            &mut graph,
            &mut out,
            kind,
            reads,
            p.outputs.iter().map(|(r, a)| (ids[r], *a)).collect(),
        );
    }
    Ok((graph, out))
}
fn resource(
    graph: &mut RenderGraph,
    cache: &mut std::collections::HashMap<(SkinningGraphLedger, u64), ResourceId>,
    role: &str,
    b: SkinningGraphBuffer,
    transient: bool,
) -> ResourceId {
    if let Some(id) = cache.get(&(b.ledger, b.allocation_id)) {
        return *id;
    }
    let id = graph.create_resource(ResourceDesc {
        id: ResourceId(0),
        name: format!(
            "skin_{:?}_{role}_allocation_{}_range_0_{}",
            b.ledger, b.allocation_id, b.logical_bytes
        ),
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(b.logical_bytes),
        transient,
    });
    cache.insert((b.ledger, b.allocation_id), id);
    id
}
