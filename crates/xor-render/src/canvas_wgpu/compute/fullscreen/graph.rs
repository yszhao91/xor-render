use super::super::{request::BoundResource, ComputeError as E};
use super::shape::Shape;
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceLease, scene::targets::AdmittedTargetAllocations,
        uploads::DeferredStagingPlan,
    },
    production::{CompiledProductionGraph, ComputeGraphResource, FullscreenGraphLayout},
};
pub(super) fn compile(
    shape: &Shape,
    buffers: &[ResourceLease],
    uploads: &[DeferredStagingPlan],
    targets: &AdmittedTargetAllocations,
    readback: Option<&ResourceLease>,
) -> Result<CompiledProductionGraph, E> {
    let mut ids = std::collections::HashMap::new();
    let mut next = 1u64;
    let mut map = |lease: &ResourceLease| {
        *ids.entry(lease.allocation_identity()).or_insert_with(|| {
            let n = next;
            next += 1;
            n
        })
    };
    let buffer_ids = buffers.iter().map(&mut map).collect::<Vec<_>>();
    let target_ids = shape
        .attachment_roles
        .iter()
        .map(|role| {
            targets
                .get(*role)
                .map(|t| map(t.lease()))
                .ok_or_else(|| E::Invalid("实际颜色/深度附件计划缺项".into()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let readback = readback.map(|lease| ComputeGraphResource {
        id: map(lease),
        bytes: lease.bytes(),
    });
    let mut layout = FullscreenGraphLayout {
        targets: shape.targets.iter().map(|i| target_ids[*i]).collect(),
        inputs: vec![Vec::new(); shape.targets.len()],
        depths: shape
            .depths
            .iter()
            .map(|d| d.map(|i| target_ids[i]))
            .collect(),
        readback,
        ..Default::default()
    };
    for ((lease, upload), id) in buffers.iter().zip(uploads).zip(&buffer_ids) {
        layout.buffers.push((
            ComputeGraphResource {
                id: *id,
                bytes: lease.bytes(),
            },
            ComputeGraphResource {
                id: next,
                bytes: upload.capacity(),
            },
        ));
        next += 1;
    }
    for (i, id) in target_ids.iter().enumerate() {
        let t = targets.get(shape.attachment_roles[i]).unwrap();
        layout.textures.push(ComputeGraphResource {
            id: *id,
            bytes: t.lease().bytes(),
        });
    }
    for i in 0..shape.targets.len() {
        for b in &shape.bindings[i] {
            let id = match b.resource {
                BoundResource::Buffer { index, .. } => Some(buffer_ids[index]),
                BoundResource::Texture { index, .. } => Some(target_ids[index]),
                _ => None,
            };
            if let Some(id) = id {
                if !layout.inputs[i].contains(&id) {
                    layout.inputs[i].push(id)
                }
            }
        }
    }
    for (i, draws) in shape.draws.iter().enumerate() {
        for (j, id) in buffer_ids.iter().enumerate() {
            if draws.iter().any(|d| d.uses_buffer(j)) && !layout.inputs[i].contains(id) {
                layout.inputs[i].push(*id);
            }
        }
    }
    for read in &shape.resource.image_reads {
        let id = target_ids[read.texture];
        if !layout.copied.contains(&id) {
            layout.copied.push(id)
        }
    }
    CompiledProductionGraph::compile_fullscreen(layout).map_err(|e| E::Invalid(e.to_string()))
}
