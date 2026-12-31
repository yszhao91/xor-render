//! 每recipe声明实际slab窗口与目标mip/面/条带；Ready主图只读完成的资源。
use super::*;
use crate::production::frame_graph::{
    assembly::add_pass, ProductionGraphError, ProductionPass as K,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
use std::collections::HashMap;
fn descriptor(
    name: String,
    kind: ResourceType,
    size: u64,
    extent: Option<[u32; 2]>,
    transient: bool,
) -> ResourceDesc {
    ResourceDesc {
        id: ResourceId(0),
        name,
        resource_type: kind,
        width: extent.map(|e| e[0]),
        height: extent.map(|e| e[1]),
        size: Some(size),
        transient,
    }
}
fn sampled(graph: &mut RenderGraph, role: &str, t: SheenGraphTexture) -> ResourceId {
    graph.create_resource(descriptor(
        format!("sheen_{role}_allocation_{}_full", t.allocation_id),
        ResourceType::Texture,
        t.logical_bytes,
        Some(t.extent),
        false,
    ))
}
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, K)>,
    layout: &SheenGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, K)>), ProductionGraphError> {
    super::validation::validate(layout)?;
    if layout.cook.is_none() && layout.samples.is_none() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let mut out = Vec::new();
    if let Some(c) = &layout.cook {
        let mut reads = c
            .source
            .map(|source| (sampled(&mut graph, "source", source), AccessMode::Read))
            .into_iter()
            .collect::<Vec<_>>();
        let mut writes = Vec::new();
        for (i, r) in c.recipes.iter().enumerate() {
            let u = graph.create_resource(descriptor(
                format!(
                    "sheen_parameters_allocation_{}_range_{}_64",
                    c.parameters.allocation_id, r.parameter_offset
                ),
                ResourceType::Buffer,
                64,
                None,
                false,
            ));
            reads.push((u, AccessMode::Read));
            let t = if r.kind == SheenGraphRecipeKind::Cube {
                c.cube.expect("已验证Cube配对")
            } else {
                c.energy
            };
            let extent = [(t.extent[0] >> r.mip).max(1), (t.extent[1] >> r.mip).max(1)];
            let region = [
                (r.groups[0] * 8).min(extent[0] - r.origin[0]),
                (r.groups[1] * 8).min(extent[1] - r.origin[1]),
            ];
            let target = graph.create_resource(descriptor(
                format!(
                    "sheen_{:?}_allocation_{}_mip_{}_face_{}_origin_{}_{}_recipe_{}",
                    r.kind, t.allocation_id, r.mip, r.face, r.origin[0], r.origin[1], i
                ),
                ResourceType::Texture,
                u64::from(region[0]) * u64::from(region[1]) * 8,
                Some(region),
                true,
            ));
            writes.push((target, AccessMode::Write));
        }
        add_pass(&mut graph, &mut out, K::SheenEnvironmentCook, reads, writes);
    }
    let samples = layout.samples.map(|s| {
        [
            sampled(&mut graph, "ready_cube", s[0]),
            sampled(&mut graph, "ready_energy", s[1]),
        ]
    });
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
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
        if matches!(
            k,
            K::HdrForward | K::GlassForward | K::HdrCoverageTransparent
        ) {
            if let Some(s) = samples {
                reads.extend(s.map(|r| (r, AccessMode::Read)));
            }
        }
        add_pass(
            &mut graph,
            &mut out,
            k,
            reads,
            p.outputs.iter().map(|(r, a)| (ids[r], *a)).collect(),
        );
    }
    Ok((graph, out))
}
