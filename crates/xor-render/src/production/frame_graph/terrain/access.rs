//! 精确paid directory/scratch范围，原selected由GpuMeshLod已有Write声明消费。
use super::TerrainGraphLayout;
use crate::production::frame_graph::{
    assembly::add_pass, ProductionGraphError, ProductionPass as P,
};
use crate::{AccessMode as A, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, P)>,
    layout: &TerrainGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, P)>), ProductionGraphError> {
    let Some(buffers) = layout.buffers() else {
        return Ok((old, mapped));
    };
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let names = ["patch_directory", "per_view_levels_a", "per_view_levels_b"];
    let terrain = std::array::from_fn::<_, 3, _>(|role| {
        let b = buffers[role];
        graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!(
                "terrain_mesh_lod_{}_allocation_{}_range_0_{}",
                names[role], b.allocation_id, b.logical_bytes
            ),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(b.logical_bytes),
            transient: false,
        })
    });
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let mut result = vec![];
    let mut found = false;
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
        let mut writes = p
            .outputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        if k == P::GpuMeshLod {
            found = true;
            reads.push((terrain[0], A::Read));
            writes.extend([(terrain[1], A::ReadWrite), (terrain[2], A::ReadWrite)]);
        }
        add_pass(&mut graph, &mut result, k, reads, writes);
    }
    if !found {
        return Err(ProductionGraphError::InvalidGraph(
            "地形目录缺真实GpuMeshLod消费者".into(),
        ));
    }
    Ok((graph, result))
}
