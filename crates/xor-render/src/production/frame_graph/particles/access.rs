//! 输入晚Copy在共同Prelude独立保真实源owner；主图只声明已预付private input读取。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionPass as P};
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, P)>,
    layout: &ParticleGraphLayout,
    auxiliary: &fg::AuxiliaryGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, P)>), ProductionGraphError> {
    if layout.emitters.is_empty() {
        return Ok((old, mapped));
    }
    let fail = || {
        ProductionGraphError::InvalidGraph(
            "粒子缺同帧HDR/真实Surface解析depth或reactive顺序".into(),
        )
    };
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let mut sim_reads = vec![];
    let mut sim_writes = vec![];
    let mut compact_reads = vec![];
    let mut compact_writes = vec![];
    let mut draw_reads = vec![];
    for (emitter, e) in layout.emitters.iter().enumerate() {
        let role = ["input", "candidate", "live", "indirect", "control", "view"];
        let b = e
            .buffers
            .iter()
            .enumerate()
            .map(|(i, b)| {
                graph.create_resource(ResourceDesc {
                    id: ResourceId(0),
                    name: format!(
                        "particle_{emitter}_{}_allocation_{}",
                        role[i], b.allocation_id
                    ),
                    resource_type: ResourceType::Buffer,
                    width: None,
                    height: None,
                    size: Some(b.logical_bytes),
                    transient: matches!(i, 1 | 2),
                })
            })
            .collect::<Vec<_>>();
        sim_reads.extend([(b[0], A::Read), (b[4], A::Read)]);
        sim_writes.push((b[1], A::Write));
        compact_reads.push((b[1], A::Read));
        compact_writes.extend([(b[2], A::Write), (b[3], A::ReadWrite)]);
        draw_reads.extend([
            (b[1], A::Read),
            (b[2], A::Read),
            (b[3], A::Read),
            (b[5], A::Read),
        ]);
    }
    let mut resolved = false;
    for a in auxiliary
        .accesses()
        .iter()
        .filter(|a| a.role == fg::AuxiliaryGraphRole::Depth)
    {
        let name = fg::auxiliary::access::resource_name(a);
        let r = old.resources().find(|r| r.name == name).ok_or_else(fail)?;
        if !draw_reads.iter().any(|(id, _)| *id == ids[&r.id]) {
            draw_reads.push((ids[&r.id], A::Read));
        }
        resolved = true;
    }
    if !resolved {
        return Err(fail());
    }
    let kind = |id| {
        mapped
            .iter()
            .find_map(|(i, k)| (*i == id).then_some(*k))
            .ok_or(ProductionGraphError::UnknownPass(id))
    };
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let last_hdr = passes
        .iter()
        .rev()
        .find(|p| {
            matches!(
                kind(p.id),
                Ok(P::HdrForward | P::GlassForward | P::HdrCoverageTransparent)
            )
        })
        .ok_or_else(fail)?
        .id;
    let resolved_depth = passes
        .iter()
        .find(|p| kind(p.id) == Ok(P::ScreenSurfaceResolve))
        .ok_or_else(fail)?
        .id;
    // AO关闭时Surface位于HDR之后；软粒子必须等解析depth真实写完。
    let draw_after = if resolved_depth.0 > last_hdr.0 {
        resolved_depth
    } else {
        last_hdr
    };
    let remap = |pairs: &[(ResourceId, A)]| {
        pairs
            .iter()
            .map(|(id, a)| (ids[id], *a))
            .collect::<Vec<_>>()
    };
    let depth = old
        .resources()
        .find(|r| r.name.starts_with("scene_depth"))
        .ok_or_else(fail)?;
    draw_reads.push((ids[&depth.id], A::Read));
    let colors = old
        .resources()
        .filter(|r| r.name.starts_with("hdr_scene"))
        .map(|r| (ids[&r.id], A::ReadWrite))
        .collect::<Vec<_>>();
    if colors.is_empty() {
        return Err(fail());
    }
    let mut out = vec![];
    let mut simulated = false;
    for p in passes {
        let k = kind(p.id)?;
        if k == P::HdrForward {
            fg::assembly::add_pass(
                &mut graph,
                &mut out,
                P::ParticleSimulation,
                sim_reads.clone(),
                sim_writes.clone(),
            );
            fg::assembly::add_pass(
                &mut graph,
                &mut out,
                P::ParticleCompact,
                compact_reads.clone(),
                compact_writes.clone(),
            );
            simulated = true;
        }
        fg::assembly::add_pass(&mut graph, &mut out, k, remap(&p.inputs), remap(&p.outputs));
        if p.id == draw_after {
            fg::assembly::add_pass(
                &mut graph,
                &mut out,
                P::ParticleDraw,
                draw_reads.clone(),
                colors.clone(),
            );
        }
        if k == P::TemporalReactive {
            // 原producer先clear；粒子同source/samples的Max Load追加，随后原maxResolve。
            fg::assembly::add_pass(
                &mut graph,
                &mut out,
                P::ParticleReactive,
                draw_reads.clone(),
                remap(&p.outputs)
                    .into_iter()
                    .map(|(id, _)| (id, A::ReadWrite))
                    .collect(),
            );
        }
    }
    if !simulated {
        return Err(fail());
    }
    Ok((graph, out))
}
