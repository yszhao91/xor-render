//! 合并已有Pass保持所有域；Copy仍原SceneUpload，Cook先于真正Main。
use super::*;
use crate::production::frame_graph::{
    assembly::add_pass, ProductionGraphError, ProductionPass as K,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
fn descriptor(name: String, r: ReflectionProbeGraphResource) -> ResourceDesc {
    let texture = r.format != ReflectionProbeGraphFormat::Uniform;
    ResourceDesc {
        id: ResourceId(0),
        name,
        resource_type: if texture {
            ResourceType::Texture
        } else {
            ResourceType::Buffer
        },
        width: texture.then_some(r.extent[0]),
        height: texture.then_some(r.extent[1]),
        size: Some(r.logical_bytes),
        transient: false,
    }
}
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, K)>,
    layout: &ReflectionProbeGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, K)>), ProductionGraphError> {
    super::validation::validate(layout)?;
    if layout.samples.is_empty() && layout.writes.is_empty() && layout.cook.is_empty() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let mut full = std::collections::HashMap::new();
    let mut resource = |g: &mut RenderGraph, r: ReflectionProbeGraphResource| {
        *full.entry(r.allocation_id).or_insert_with(|| {
            g.create_resource(descriptor(
                format!("probe_allocation_{}_full", r.allocation_id),
                r,
            ))
        })
    };
    let writes = layout
        .writes
        .iter()
        .map(|r| (resource(&mut graph, *r), AccessMode::Write))
        .collect::<Vec<_>>();
    let samples = layout
        .samples
        .iter()
        .map(|r| (resource(&mut graph, *r), AccessMode::Read))
        .collect::<Vec<_>>();
    let mut cook_reads = Vec::new();
    let mut cook_writes = Vec::new();
    for (i, a) in layout.cook.iter().enumerate() {
        let x = &a.access;
        // 完整owner负责跨Pass真实依赖；窗口保留原recipe/初始化证明，不能与Copy割裂。
        let owner = resource(&mut graph, a.resource);
        if matches!(x.mode, AccessMode::Read | AccessMode::ReadWrite)
            && !cook_reads.contains(&(owner, AccessMode::Read))
        {
            cook_reads.push((owner, AccessMode::Read));
        }
        if matches!(x.mode, AccessMode::Write | AccessMode::ReadWrite)
            && !cook_writes.contains(&(owner, AccessMode::Write))
        {
            cook_writes.push((owner, AccessMode::Write));
        }
        // 图窗口只计这一真实子资源/参数行；完整descriptor仍由layout独立验证。
        let mut window = a.resource;
        window.extent = x.extent;
        window.layers = 1;
        window.mip_count = 1;
        window.logical_bytes = if window.format == ReflectionProbeGraphFormat::Uniform {
            64
        } else {
            u64::from(x.extent[0])
                * u64::from(x.extent[1])
                * if window.format == ReflectionProbeGraphFormat::Rgba32Float {
                    16
                } else {
                    8
                }
        };
        let id=graph.create_resource(descriptor(format!("probe_allocation_{}_role_{:?}_mip_{}_face_{:?}_origin_{}_{}_extent_{}_{}_recipe_{:?}_access_{}",a.resource.allocation_id,x.role,x.mip,x.face,x.origin[0],x.origin[1],x.extent[0],x.extent[1],x.recipe_index,i),window));
        match x.mode {
            AccessMode::Read => cook_reads.push((id, x.mode)),
            AccessMode::Write => cook_writes.push((id, x.mode)),
            AccessMode::ReadWrite => {
                cook_reads.push((id, AccessMode::Read));
                cook_writes.push((id, AccessMode::Write));
            }
        }
    }
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let has_upload = mapped.iter().any(|(_, k)| *k == K::SceneUpload);
    let mut out = Vec::new();
    if !writes.is_empty() && !has_upload {
        add_pass(&mut graph, &mut out, K::SceneUpload, vec![], writes.clone());
    }
    let mut inserted = false;
    for p in passes {
        let k = mapped
            .iter()
            .find_map(|(id, k)| (*id == p.id).then_some(*k))
            .ok_or(ProductionGraphError::UnknownPass(p.id))?;
        if !inserted
            && matches!(
                k,
                K::HdrForward | K::GlassForward | K::HdrCoverageTransparent
            )
        {
            if !layout.cook.is_empty() {
                add_pass(
                    &mut graph,
                    &mut out,
                    K::ReflectionProbeCook,
                    cook_reads.clone(),
                    cook_writes.clone(),
                );
            }
            inserted = true;
        }
        let mut reads = p
            .inputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        let mut outputs = p
            .outputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        if k == K::SceneUpload {
            outputs.extend(writes.iter().copied());
        }
        if matches!(
            k,
            K::HdrForward | K::GlassForward | K::HdrCoverageTransparent
        ) {
            reads.extend(samples.iter().copied());
        }
        add_pass(&mut graph, &mut out, k, reads, outputs);
    }
    if !layout.cook.is_empty() && !inserted {
        return Err(ProductionGraphError::InvalidGraph(
            "Probe Cook缺实际Main消费者".into(),
        ));
    }
    Ok((graph, out))
}
