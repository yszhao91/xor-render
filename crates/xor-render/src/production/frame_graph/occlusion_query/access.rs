//! 先真实M1，再Count读取全部可查询mip；Shadow caster仍独立且不读HZB。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionGraphError, ProductionPass as P};
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, P)>,
    layout: &OcclusionQueryGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, P)>), ProductionGraphError> {
    if !layout.enabled() {
        return Ok((old, mapped));
    }
    let fail =
        || ProductionGraphError::InvalidGraph("M2缺同帧M1 producer或实际可见性消费者".into());
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut queries = vec![];
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for mut r in resources {
        if let Some(v) = layout
            .views
            .iter()
            .find(|v| r.name == format!("occluder_current_hzb_{}", v.producer_ordinal))
        {
            let t = v.source;
            r.name = format!(
                "occluder_current_hzb_{}_allocation_{}_mips_0_{}",
                v.producer_ordinal, t.allocation_id, t.mip_count
            );
            r.width = Some(t.extent[0]);
            r.height = Some(t.extent[1]);
            r.size = Some(t.logical_bytes);
            let id = graph.create_resource(r.clone());
            ids.insert(r.id, id);
            queries.push((id, A::Read));
        } else {
            ids.insert(r.id, graph.create_resource(r));
        }
    }
    if queries.len() != layout.views.len() {
        return Err(fail());
    }
    let u = layout.uniform.unwrap();
    queries.push((
        graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!(
                "occlusion_query_view_uniform_allocation_{}_range_0_{}",
                u.allocation_id, u.logical_bytes
            ),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(u.logical_bytes),
            transient: false,
        }),
        A::Read,
    ));
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let kind = |id| {
        mapped
            .iter()
            .find_map(|(i, k)| (*i == id).then_some(*k))
            .unwrap()
    };
    let producer = passes
        .iter()
        .copied()
        .filter(|p| {
            matches!(
                kind(p.id),
                P::SeedSelection | P::OccluderDepth | P::HzbBuild
            )
        })
        .collect::<Vec<_>>();
    if !producer.iter().any(|p| kind(p.id) == P::OccluderDepth)
        || !producer.iter().any(|p| kind(p.id) == P::HzbBuild)
    {
        return Err(fail());
    }
    let remap =
        |pairs: &[(ResourceId, A)]| pairs.iter().map(|(r, a)| (ids[r], *a)).collect::<Vec<_>>();
    let mut out = vec![];
    let mut inserted = false;
    for p in passes {
        let k = kind(p.id);
        if matches!(k, P::SeedSelection | P::OccluderDepth | P::HzbBuild) {
            continue;
        }
        let mut inputs = remap(&p.inputs);
        if matches!(k, P::GpuVisibility | P::GpuMeshLod) {
            if !inserted {
                for q in &producer {
                    fg::assembly::add_pass(
                        &mut graph,
                        &mut out,
                        kind(q.id),
                        remap(&q.inputs),
                        remap(&q.outputs),
                    );
                }
                inserted = true;
            }
            inputs.extend_from_slice(&queries);
        }
        fg::assembly::add_pass(&mut graph, &mut out, k, inputs, remap(&p.outputs));
    }
    if !inserted {
        return Err(fail());
    }
    Ok((graph, out))
}
