//! 同一Graph ResourceId明确Read HDR/Depth和Write Post；Copy与draw由同Pass顺序编码。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionPass};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    layout: &ScenePostGraphLayout,
    auxiliary: &fg::AuxiliaryGraphLayout,
    source: ResourceId,
) -> ResourceId {
    let Some(output) = layout.output else {
        return source;
    };
    debug_assert_ne!(layout.active_view_mask, 0);
    let depth = auxiliary
        .accesses()
        .iter()
        .find(|a| a.role == fg::AuxiliaryGraphRole::Depth)
        .expect("ScenePost有效视图已经联合请求真实解析深度");
    let name = fg::auxiliary::access::resource_name(depth);
    let depth = graph
        .resources()
        .find(|r| r.name == name)
        .expect("原Surface Resolve已导入")
        .id;
    let target = graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: format!("scene_post_hdr_{}", output.allocation_id),
        resource_type: ResourceType::Texture,
        width: Some(output.extent[0]),
        height: Some(output.extent[1]),
        size: Some(output.logical_bytes),
        transient: true,
    });
    let mut inputs = vec![(source, AccessMode::Read), (depth, AccessMode::Read)];
    if let Some(u) = layout.uniform {
        let uniform = graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: format!("scene_post_view_{}", u.allocation_id),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(u.logical_bytes),
            transient: false,
        });
        inputs.push((uniform, AccessMode::Read));
    }
    fg::assembly::add_pass(
        graph,
        mapped,
        ProductionPass::AuthorScenePost,
        inputs,
        vec![(target, AccessMode::Write)],
    );
    target
}
