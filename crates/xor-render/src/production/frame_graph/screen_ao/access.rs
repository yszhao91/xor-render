//! 复制原联合图全部描述，只移动Surface前置并插入两个实际AO阶段。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionGraphError, ProductionPass as P};
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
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
    // SSAO提前执行Surface并完成独立解析后，主图在原生深度上继续绘制。
    // 不增设第二资源，也不让两个同名allocation绕过图上的WAR/WAW依赖。
    let shared = if auxiliary.shared_main_depth {
        let depth = auxiliary
            .accesses()
            .iter()
            .find(|a| a.role == fg::AuxiliaryGraphRole::SourceDepth)
            .ok_or_else(fail)?;
        let name = fg::auxiliary::access::resource_name(depth);
        let surface = resources
            .iter()
            .find(|r| r.name == name)
            .ok_or_else(fail)?
            .id;
        let base = if depth.sample_count > 1 {
            "scene_depth_msaa"
        } else {
            "scene_depth"
        };
        let canonical = format!("{base}_allocation_{}", depth.texture.allocation_id);
        let main = resources
            .iter_mut()
            .find(|r| r.name == base || r.name == canonical)
            .ok_or_else(fail)?;
        main.name = canonical;
        main.size = Some(depth.texture.logical_bytes);
        main.width = Some(depth.extent[0]);
        main.height = Some(depth.extent[1]);
        Some((surface, main.id))
    } else {
        None
    };
    for r in resources {
        if shared.is_none_or(|(surface, _)| surface != r.id) {
            ids.insert(r.id, graph.create_resource(r));
        }
    }
    if let Some((surface, main)) = shared {
        ids.insert(surface, ids[&main]);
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
                let mut writes = remap(&surface.outputs);
                // 只在同帧 AO 重排后建立表面→主图边，普通 Resolve 不采样辐亮度。
                if let (P::ScreenSurface, Some(pair)) = (kind(surface.id), auxiliary.split_light) {
                    let [w, h] = layout.extent;
                    for (allocation, bytes) in pair
                        .into_iter()
                        .chain(auxiliary.deferred_material.into_iter().flatten())
                    {
                        let id = graph.create_resource(ResourceDesc {
                            id: ResourceId(0),
                            name: format!("surface_light_allocation_{allocation}"),
                            resource_type: ResourceType::Texture,
                            width: Some(w),
                            height: Some(h),
                            size: Some(bytes),
                            transient: true,
                        });
                        writes.push((id, A::Write));
                        inputs.push((id, A::Read));
                    }
                }
                fg::assembly::add_pass(
                    &mut graph,
                    &mut out,
                    kind(surface.id),
                    remap(&surface.inputs),
                    writes,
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
            if let Some((_, main)) = shared {
                inputs.push((ids[&main], A::Read));
                // 主图逐样本回退透射深度，须延长原始法线附件的读寿命到 HDR。
                if mapped.iter().any(|(_, kind)| *kind == P::GlassForward) {
                    let marker = auxiliary
                        .accesses()
                        .iter()
                        .find(|a| a.role == fg::AuxiliaryGraphRole::SourceNormalRoughness)
                        .ok_or_else(fail)?;
                    let name = fg::auxiliary::access::resource_name(marker);
                    let normal = old.resources().find(|r| r.name == name).ok_or_else(fail)?;
                    inputs.push((ids[&normal.id], A::Read));
                }
            }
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
