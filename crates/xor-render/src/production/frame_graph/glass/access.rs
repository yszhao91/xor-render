//! 保留全部原实际读取域；插入玻璃前后资源版本而不是只改Pass数组。
use super::*;
use crate::production::frame_graph::{
    ProductionGraphError, ProductionPass as K, assembly::add_pass,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, K)>,
    layout: &GlassGraphLayout,
    sources: Option<GlassGraphSources>,
) -> Result<(RenderGraph, Vec<(PassId, K)>), ProductionGraphError> {
    if !layout.enabled() {
        return Ok((old, mapped));
    }
    let sources = sources.unwrap();
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut desc = old.resources().cloned().collect::<Vec<_>>();
    desc.sort_by_key(|v| v.id.0);
    let mut hdr = None;
    let mut depth = None;
    for mut r in desc {
        let id = r.id;
        let base = r.name.split("_allocation_").next().unwrap();
        let source = match base {
            "hdr_scene" => {
                hdr = Some(id);
                Some(sources.hdr)
            }
            "scene_depth" | "scene_depth_msaa" => {
                depth = Some(id);
                Some(sources.depth)
            }
            _ => None,
        };
        if let Some(s) = source {
            // 玻璃读取同一主附件。保留主图规范名，使后续捕获与 TAA 仍可核对原分配。
            let name = format!("{base}_allocation_{}", s.allocation_id);
            if r.name != base && r.name != name {
                return Err(ProductionGraphError::InvalidGraph(format!(
                    "透射与主图的附件分配不一致：{} / {name}",
                    r.name
                )));
            }
            r.name = name;
            r.size = Some(s.logical_bytes);
            r.width = Some(sources.extent[0]);
            r.height = Some(sources.extent[1]);
        }
        ids.insert(id, graph.create_resource(r));
    }
    let hdr = *ids
        .get(&hdr.ok_or_else(|| ProductionGraphError::InvalidGraph("玻璃缺HDR来源".into()))?)
        .unwrap();
    let depth = *ids.get(&depth.unwrap()).unwrap();
    let mut snapshot_in = vec![(hdr, AccessMode::Read), (depth, AccessMode::Read)];
    let mut snapshot_out = Vec::new();
    let mut pyramid_in = Vec::new();
    let mut pyramid_out = Vec::new();
    let mut glass_in = Vec::new();
    for view in &layout.views {
        let mut w = view.extent[0];
        let mut h = view.extent[1];
        for mip in 0..view.mip_count {
            let id = resource(
                &mut graph,
                format!(
                    "glass_color_allocation_{}_mip_{mip}",
                    view.color.allocation_id
                ),
                ResourceType::Texture,
                u64::from(w) * u64::from(h) * 8,
                Some([w, h]),
                true,
            );
            glass_in.push((id, AccessMode::Read));
            if mip == 0 {
                snapshot_out.push((id, AccessMode::Write));
                pyramid_in.push((id, AccessMode::Read));
            } else {
                pyramid_out.push((id, AccessMode::Write));
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        let id = resource(
            &mut graph,
            format!("glass_depth_allocation_{}", view.depth.allocation_id),
            ResourceType::Texture,
            view.depth.logical_bytes,
            Some(view.extent),
            true,
        );
        snapshot_out.push((id, AccessMode::Write));
        glass_in.push((id, AccessMode::Read));
    }
    for (name, b) in std::iter::once(("target_view", layout.view_uniform.unwrap()))
        .chain(std::iter::once((
            "table_draw",
            layout.draw_uniform.unwrap(),
        )))
        .chain(
            layout
                .sampling
                .iter()
                .copied()
                .map(|v| ("table_sampling", v)),
        )
    {
        let id = resource(
            &mut graph,
            format!(
                "glass_{name}_allocation_{}_range_0_{}",
                b.allocation_id, b.logical_bytes
            ),
            ResourceType::Buffer,
            b.logical_bytes,
            None,
            false,
        );
        glass_in.push((id, AccessMode::Read));
        if name == "target_view" {
            snapshot_in.push((id, AccessMode::Read));
        }
    }
    let mut out = Vec::new();
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    for p in passes {
        let kind = mapped
            .iter()
            .find_map(|(id, k)| (*id == p.id).then_some(*k))
            .unwrap();
        let inputs = p
            .inputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        let outputs = p
            .outputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        add_pass(&mut graph, &mut out, kind, inputs.clone(), outputs.clone());
        if kind == K::HdrForward {
            add_pass(
                &mut graph,
                &mut out,
                K::OpaqueSnapshot,
                snapshot_in.clone(),
                snapshot_out.clone(),
            );
            // 具体mip内依赖由后端独立RenderPass顺序实现；图描述整体L0→其余完整链。
            add_pass(
                &mut graph,
                &mut out,
                K::OpaquePyramid,
                pyramid_in.clone(),
                pyramid_out.clone(),
            );
            let mut reads = inputs.clone();
            reads.extend_from_slice(&glass_in);
            reads.extend([(hdr, AccessMode::Read), (depth, AccessMode::Read)]);
            let writes = outputs
                .iter()
                .map(|(r, _)| (*r, AccessMode::ReadWrite))
                .collect();
            add_pass(&mut graph, &mut out, K::GlassForward, reads, writes);
            let mut reads = inputs;
            reads.extend([(hdr, AccessMode::Read), (depth, AccessMode::Read)]);
            add_pass(
                &mut graph,
                &mut out,
                K::HdrCoverageTransparent,
                reads,
                outputs
                    .iter()
                    .map(|(r, _)| (*r, AccessMode::ReadWrite))
                    .collect(),
            );
        }
    }
    Ok((graph, out))
}
fn resource(
    g: &mut RenderGraph,
    name: String,
    resource_type: ResourceType,
    bytes: u64,
    extent: Option<[u32; 2]>,
    transient: bool,
) -> ResourceId {
    g.create_resource(ResourceDesc {
        id: ResourceId(0),
        name,
        resource_type,
        width: extent.map(|v| v[0]),
        height: extent.map(|v| v[1]),
        size: Some(bytes),
        transient,
    })
}
