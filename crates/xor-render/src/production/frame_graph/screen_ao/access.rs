//! 复制原联合图全部描述，只移动Surface前置并插入两个实际AO阶段。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionGraphError, ProductionPass as P};
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(super) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, P)>,
    layout: &ScreenAoGraphLayout,
    auxiliary: &fg::AuxiliaryGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, P)>), ProductionGraphError> {
    if !layout.enabled() {
        return Ok((old, mapped));
    }
    let fail = || ProductionGraphError::InvalidGraph("SSAO缺真实Surface/HDR资源或阶段".into());
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let mut source = vec![];
    for access in auxiliary.accesses().iter().filter(|a| {
        matches!(
            a.role,
            fg::AuxiliaryGraphRole::Depth | fg::AuxiliaryGraphRole::NormalRoughness
        )
    }) {
        let name = fg::auxiliary::access::resource_name(access);
        let original = old.resources().find(|r| r.name == name).ok_or_else(fail)?;
        source.push((ids[&original.id], A::Read));
    }
    let texture = |g: &mut RenderGraph, label: &str, t: fg::AuxiliaryGraphTexture| {
        g.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!("screen_ao_{label}_allocation_{}", t.allocation_id),
            resource_type: ResourceType::Texture,
            width: Some(layout.extent[0]),
            height: Some(layout.extent[1]),
            size: Some(t.logical_bytes),
            transient: true,
        })
    };
    let raw = texture(&mut graph, "raw", layout.raw.unwrap());
    let filtered = texture(&mut graph, "filtered", layout.filtered.unwrap());
    let u = layout.uniform.unwrap();
    let uniform = graph.create_resource(ResourceDesc {
        id: ResourceId(0),
        name: format!("screen_ao_view_uniform_allocation_{}", u.allocation_id),
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(u.logical_bytes),
        transient: false,
    });
    source.push((uniform, A::Read));
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let kind = |id| {
        mapped
            .iter()
            .find_map(|(i, k)| (*i == id).then_some(*k))
            .unwrap()
    };
    let surfaces = passes
        .iter()
        .copied()
        .filter(|p| matches!(kind(p.id), P::ScreenSurface | P::ScreenSurfaceResolve))
        .collect::<Vec<_>>();
    if surfaces.len() != 2 {
        return Err(fail());
    }
    let remap =
        |pairs: &[(ResourceId, A)]| pairs.iter().map(|(r, a)| (ids[r], *a)).collect::<Vec<_>>();
    let mut out = vec![];
    let mut inserted = false;
    for p in passes {
        let k = kind(p.id);
        if matches!(k, P::ScreenSurface | P::ScreenSurfaceResolve) {
            continue;
        }
        let mut inputs = remap(&p.inputs);
        if k == P::HdrForward {
            for surface in &surfaces {
                fg::assembly::add_pass(
                    &mut graph,
                    &mut out,
                    kind(surface.id),
                    remap(&surface.inputs),
                    remap(&surface.outputs),
                );
            }
            fg::assembly::add_pass(
                &mut graph,
                &mut out,
                P::ScreenAo,
                source.clone(),
                vec![(raw, A::Write)],
            );
            let mut reads = source.clone();
            reads.push((raw, A::Read));
            fg::assembly::add_pass(
                &mut graph,
                &mut out,
                P::ScreenAoFilter,
                reads,
                vec![(filtered, A::Write)],
            );
            inputs.push((filtered, A::Read));
            inserted = true;
        }
        // 玻璃及普通Blend也用同indirect函数；不同渲染族仍读同一真实atlas。
        if matches!(k, P::GlassForward | P::HdrCoverageTransparent) {
            inputs.push((filtered, A::Read));
        }
        fg::assembly::add_pass(&mut graph, &mut out, k, inputs, remap(&p.outputs));
    }
    if !inserted {
        return Err(fail());
    }
    Ok((graph, out))
}
