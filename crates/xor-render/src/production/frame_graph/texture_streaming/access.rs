//! 原FrameUploads已经在图执行前编码Copy；此节点描述真实边界，不重复复制。
use super::TextureStreamingGraphLayout;
use crate::production::frame_graph::{assembly::add_pass, ProductionGraphError, ProductionPass};
use crate::production::MaterialGraphLayout;
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
use std::collections::HashMap;

pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, ProductionPass)>,
    layout: &TextureStreamingGraphLayout,
    materials: &MaterialGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, ProductionPass)>), ProductionGraphError> {
    if layout.writes().is_empty() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for resource in resources {
        ids.insert(resource.id, graph.create_resource(resource));
    }
    let mut out = Vec::new();
    let writes = layout
        .writes()
        .iter()
        .map(|t| -> Result<_, ProductionGraphError> {
            // 仅MaterialTexture封闭预算域的真实lease id；Planned None不匹配旧Copy。
            if let Some(root) = materials.texture_root_for_allocation(t.allocation_id) {
                let source = &materials.textures[root];
                if source.extent != t.extent
                    || source.mip_count != t.mip_count
                    || source.format != t.format
                    || source.logical_bytes() != Some(t.logical_bytes)
                {
                    return Err(ProductionGraphError::InvalidGraph(
                        "材质重放目标与同版物理根descriptor不一致".into(),
                    ));
                }
                let prefix = format!("material_texture_{root}_");
                let id = old
                    .resources()
                    .find(|r| r.name.starts_with(&prefix))
                    .and_then(|r| ids.get(&r.id).copied())
                    .ok_or_else(|| {
                        ProductionGraphError::InvalidGraph(
                            "材质重放根缺少同一Main/Mask读取资源".into(),
                        )
                    })?;
                return Ok((id, AccessMode::Write));
            }
            // 旧根已不被本帧采样仍有真实Copy/票据；不能丢掉日志或伪接另一个新根。
            let id = graph.create_resource(ResourceDesc {
                id: ResourceId(0),
                name: format!(
                    "texture_streaming_candidate_allocation_{}_mips_{}_format_{:?}",
                    t.allocation_id, t.mip_count, t.format
                ),
                resource_type: ResourceType::Texture,
                width: Some(t.extent[0]),
                height: Some(t.extent[1]),
                size: Some(t.logical_bytes),
                transient: true,
            });
            Ok((id, AccessMode::Write))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let has_upload = mapped
        .iter()
        .any(|(_, kind)| *kind == ProductionPass::SceneUpload);
    if !writes.is_empty() && !has_upload {
        add_pass(
            &mut graph,
            &mut out,
            ProductionPass::SceneUpload,
            Vec::new(),
            writes.clone(),
        );
    }
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    for pass in passes {
        let kind = mapped
            .iter()
            .find_map(|(id, kind)| (*id == pass.id).then_some(*kind))
            .ok_or(ProductionGraphError::UnknownPass(pass.id))?;
        // 新root/旧重放使用一个真实Copy边界；候选仍不追加Main读取。
        let mut outputs = pass
            .outputs
            .iter()
            .map(|(id, access)| (ids[id], *access))
            .collect::<Vec<_>>();
        if kind == ProductionPass::SceneUpload {
            for write in &writes {
                if !outputs.contains(write) {
                    outputs.push(*write);
                }
            }
        }
        add_pass(
            &mut graph,
            &mut out,
            kind,
            pass.inputs
                .iter()
                .map(|(id, access)| (ids[id], *access))
                .collect(),
            outputs,
        );
    }
    Ok((graph, out))
}
