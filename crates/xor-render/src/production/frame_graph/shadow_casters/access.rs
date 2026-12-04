//! Compute的实际输出随后由Shadow读，不将主视图visible误接为caster。
use super::{ShadowCasterGraphLayout, ShadowCasterGraphRole};
use crate::production::frame_graph::{assembly::add_pass, resources, ProductionPass};
use crate::{AccessMode, RenderGraph, ResourceDesc, ResourceId, ResourceType};

pub(in crate::production::frame_graph) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(crate::PassId, ProductionPass)>,
    layout: &ShadowCasterGraphLayout,
) -> Vec<(ResourceId, AccessMode)> {
    use ShadowCasterGraphRole::*;
    if !layout.enabled() {
        return Vec::new();
    }
    let mut input = [
        "world_object_bounds",
        "draw_object_refs",
        "object_identity_meta",
    ]
    .map(|name| {
        // 与camera读取同一外部输入；不能把同一实际表重复描述为两个资源。
        let existing = graph
            .resources()
            .find(|row| row.name == name)
            .map(|row| row.id);
        (
            existing
                .unwrap_or_else(|| resources::resource(graph, name, ResourceType::Buffer, false)),
            AccessMode::Read,
        )
    })
    .to_vec();
    let mut output = Vec::new();
    let mut raster = Vec::new();
    for row in &layout.buffers {
        let id = graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: format!("shadow_caster_{:?}_{}", row.role, row.allocation_id),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(row.logical_bytes),
            transient: matches!(row.role, Scratch | Visible | Indirect),
        });
        match row.role {
            Params | Catalog | ScanStages => input.push((id, AccessMode::Read)),
            Scratch | Visible | Indirect => output.push((id, AccessMode::Write)),
            Bases => {}
        }
        if matches!(row.role, Visible | Indirect | Bases) {
            raster.push((id, AccessMode::Read));
        }
    }
    add_pass(
        graph,
        mapped,
        ProductionPass::ShadowCasterSelection,
        input,
        output,
    );
    raster
}
