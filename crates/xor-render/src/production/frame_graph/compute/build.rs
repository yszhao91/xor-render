use super::{
    super::{ProductionGraphError as Error, ProductionPass as Pass},
    ComputeGraphLayout,
};
use crate::{
    AccessMode as A, PassDesc, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType,
};
#[cfg_attr(
    not(any(test, feature = "wgpu-backend")),
    allow(dead_code, reason = "同一任务图构建供GPU执行器与CPU合同测试调用")
)]
pub(super) fn passes(l: &ComputeGraphLayout) -> Result<Vec<Pass>, Error> {
    let mut graph = RenderGraph::new();
    let mut directory = std::collections::HashMap::new();
    for (resource, kind, extent) in l
        .buffers
        .iter()
        .flat_map(|b| {
            [
                (b.resource, ResourceType::Buffer, None),
                (b.upload, ResourceType::Buffer, None),
            ]
        })
        .chain(l.textures.iter().flat_map(|t| {
            std::iter::once((t.resource, ResourceType::Texture, Some(t.extent)))
                .chain(t.uploads.iter().map(|u| (*u, ResourceType::Buffer, None)))
        }))
        .chain(l.readback.map(|r| (r, ResourceType::Buffer, None)))
    {
        let id = graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!("author_compute_owner_{}", resource.id),
            resource_type: kind,
            width: extent.map(|v| v[0]),
            height: extent.map(|v| v[1]),
            size: Some(resource.bytes),
            transient: false,
        });
        directory.insert(resource.id, id);
    }
    let mut mapped = Vec::new();
    let mut add = |kind, inputs, outputs| {
        let id = graph.add_pass(PassDesc {
            id: PassId(0),
            name: format!("{kind:?}"),
            inputs,
            outputs,
        });
        mapped.push((id, kind));
    };
    if !(l.buffers.is_empty() && l.textures.is_empty()) {
        let inputs = l
            .buffers
            .iter()
            .map(|b| (directory[&b.upload.id], A::Read))
            .chain(
                l.textures
                    .iter()
                    .flat_map(|t| t.uploads.iter().map(|u| (directory[&u.id], A::Read))),
            )
            .collect();
        let outputs = l
            .buffers
            .iter()
            .map(|b| (directory[&b.resource.id], A::Write))
            .chain(
                l.textures
                    .iter()
                    .map(|t| (directory[&t.resource.id], A::Write)),
            )
            .collect();
        add(Pass::AuthorComputeUpload, inputs, outputs);
    }
    let inputs = l
        .buffers
        .iter()
        .filter(|b| b.read)
        .map(|b| (directory[&b.resource.id], A::Read))
        .chain(
            l.textures
                .iter()
                .filter(|t| t.read)
                .map(|t| (directory[&t.resource.id], A::Read)),
        )
        .collect();
    let outputs = l
        .buffers
        .iter()
        .filter(|b| b.write)
        .map(|b| (directory[&b.resource.id], A::Write))
        .chain(
            l.textures
                .iter()
                .filter(|t| t.write)
                .map(|t| (directory[&t.resource.id], A::Write)),
        )
        .collect();
    add(Pass::AuthorCompute, inputs, outputs);
    if let Some(target) = l.readback {
        let mut inputs = Vec::new();
        for source in l
            .copies
            .iter()
            .map(|c| c.source)
            .chain(l.texture_copies.iter().map(|c| c.source))
        {
            let row = (directory[&source], A::Read);
            if !inputs.contains(&row) {
                inputs.push(row)
            }
        }
        add(
            Pass::AuthorComputeReadback,
            inputs,
            vec![(directory[&target.id], A::Write)],
        );
    }
    graph
        .topological_sort()
        .map_err(|e| Error::InvalidGraph(e.to_string()))?
        .into_iter()
        .map(|id| {
            mapped
                .iter()
                .find_map(|(a, b)| (*a == id).then_some(*b))
                .ok_or(Error::UnknownPass(id))
        })
        .collect()
}
