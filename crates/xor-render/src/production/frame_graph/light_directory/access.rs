//! 实际身份+容量+range联合图；分段是一个allocation的足迹，绝不重复收owner费用。
use super::*;
use crate::production::frame_graph::{assembly::add_pass, ProductionPass};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};

pub(in crate::production::frame_graph) struct LightAccess {
    pub tiles_inputs: Vec<(ResourceId, AccessMode)>,
    pub tiles_outputs: Vec<(ResourceId, AccessMode)>,
    pub hdr: Vec<(ResourceId, AccessMode)>,
    count_inputs: Vec<(ResourceId, AccessMode)>,
    count_outputs: Vec<(ResourceId, AccessMode)>,
    scan_inputs: Vec<(ResourceId, AccessMode)>,
    scan_outputs: Vec<(ResourceId, AccessMode)>,
    scatter_inputs: Vec<(ResourceId, AccessMode)>,
    scatter_outputs: Vec<(ResourceId, AccessMode)>,
}
pub(in crate::production::frame_graph) fn import(
    graph: &mut RenderGraph,
    layout: &LocalLightDirectoryGraphLayout,
) -> LightAccess {
    let mut out = LightAccess {
        tiles_inputs: vec![],
        tiles_outputs: vec![],
        hdr: vec![],
        count_inputs: vec![],
        count_outputs: vec![],
        scan_inputs: vec![],
        scan_outputs: vec![],
        scatter_inputs: vec![],
        scatter_outputs: vec![],
    };
    if layout.views().is_empty() {
        let lights = crate::production::frame_graph::resources::resource(
            graph,
            "local_light_rows",
            ResourceType::Buffer,
            false,
        );
        let mask = crate::production::frame_graph::resources::resource(
            graph,
            "local_light_tile_masks",
            ResourceType::Buffer,
            false,
        );
        out.tiles_inputs.push((lights, AccessMode::Read));
        out.tiles_outputs.push((mask, AccessMode::Write));
        out.hdr
            .extend([(lights, AccessMode::Read), (mask, AccessMode::Read)]);
        return out;
    }
    for view in layout.views() {
        let lights = range(graph, "rows", view.lights, whole(view.lights), false);
        let params = range(graph, "camera", view.params, whole(view.params), false);
        let bitmap_bytes = (u64::from(view.extent[0].div_ceil(32))
            * u64::from(view.extent[1].div_ceil(32))
            + u64::from(view.depth_slices))
            * u64::from(view.words)
            * 4;
        let bitmap = range(
            graph,
            "bitmap",
            view.mask,
            LocalLightGraphRange {
                offset: 0,
                bytes: bitmap_bytes,
            },
            true,
        );
        out.tiles_inputs
            .extend([(lights, AccessMode::Read), (params, AccessMode::Read)]);
        out.tiles_outputs.push((bitmap, AccessMode::Write));
        out.hdr
            .extend([(lights, AccessMode::Read), (bitmap, AccessMode::Read)]);
        if let Some(dir) = view.directory {
            let headers = range(graph, "headers", view.mask, dir.headers, true);
            let ids = range(graph, "word_ids", view.mask, dir.word_ids, true);
            let scratch = range(graph, "scan", dir.scratch, whole(dir.scratch), true);
            let uniform = range(
                graph,
                "layout",
                dir.static_uniform,
                whole(dir.static_uniform),
                false,
            );
            // Tiles实际clear整个packed缓冲，随后各Compute覆盖自己的分段。
            out.tiles_outputs
                .extend([(headers, AccessMode::Write), (ids, AccessMode::Write)]);
            out.count_inputs
                .extend([(bitmap, AccessMode::Read), (uniform, AccessMode::Read)]);
            out.count_outputs
                .extend([(headers, AccessMode::Write), (scratch, AccessMode::Write)]);
            out.scan_inputs
                .extend([(scratch, AccessMode::Read), (uniform, AccessMode::Read)]);
            out.scan_outputs.push((scratch, AccessMode::ReadWrite));
            out.scatter_inputs.extend([
                (bitmap, AccessMode::Read),
                (scratch, AccessMode::Read),
                (uniform, AccessMode::Read),
            ]);
            out.scatter_outputs
                .extend([(headers, AccessMode::ReadWrite), (ids, AccessMode::Write)]);
            out.hdr
                .extend([(headers, AccessMode::Read), (ids, AccessMode::Read)]);
        }
    }
    out
}
pub(in crate::production::frame_graph) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    access: &LightAccess,
) {
    if access.count_outputs.is_empty() {
        return;
    }
    for (kind, input, output) in [
        (
            ProductionPass::LocalLightClusterCount,
            &access.count_inputs,
            &access.count_outputs,
        ),
        (
            ProductionPass::LocalLightClusterScan,
            &access.scan_inputs,
            &access.scan_outputs,
        ),
        (
            ProductionPass::LocalLightClusterScatter,
            &access.scatter_inputs,
            &access.scatter_outputs,
        ),
    ] {
        add_pass(graph, mapped, kind, input.clone(), output.clone());
    }
}
fn whole(buffer: LocalLightGraphBuffer) -> LocalLightGraphRange {
    LocalLightGraphRange {
        offset: 0,
        bytes: buffer.capacity_bytes,
    }
}
fn range(
    graph: &mut RenderGraph,
    role: &str,
    buffer: LocalLightGraphBuffer,
    footprint: LocalLightGraphRange,
    transient: bool,
) -> ResourceId {
    let name = format!(
        "local_light_{role}_allocation_{}_capacity_{}_range_{}_{}",
        buffer.allocation_id, buffer.capacity_bytes, footprint.offset, footprint.bytes
    );
    if let Some(id) = graph.resources().find(|r| r.name == name).map(|r| r.id) {
        return id;
    }
    graph.create_resource(ResourceDesc {
        id: ResourceId(0),
        name,
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(footprint.bytes),
        transient,
    })
}
