//! 实际producer与Resolve共用同一ResourceId；共享atlas不重复导入。
use super::AuxiliaryGraphLayout;
use crate::production::frame_graph::{ProductionGraphError, ProductionPass};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};

pub(in crate::production::frame_graph) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    layout: &AuxiliaryGraphLayout,
    mut raster_inputs: Vec<(ResourceId, AccessMode)>,
) {
    if !layout.enabled() {
        return;
    }
    if let Some(ids) = layout.source_ids() {
        raster_inputs.push((
            graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("surface_source_ids_{}_{:?}", ids.allocation_id, ids.usage),
                resource_type: ResourceType::Buffer,
                width: None,
                height: None,
                size: Some(ids.logical_bytes),
                transient: false,
            }),
            AccessMode::Read,
        ));
    }
    // 保守语义读取域，不表示各有独立allocation或已知精确容量/区间。
    // Storage读取TRS/Appearance/DrawRef/Meta与Fragment材质表；Attributes从144B实例
    // 属性读取对应变换/外观/层资格，并按组读取材质Uniform；两者共享原View Uniform。
    // 此处补齐绑定依赖，GRA-02的真实owner/子区间与跨帧版本合同仍未闭合。
    for name in [
        "surface_scene_instance_transforms",
        "surface_scene_instance_appearances",
        "surface_draw_object_refs",
        "surface_object_metadata",
        "surface_material_parameters",
        "surface_view_uniforms",
    ] {
        raster_inputs.push((
            super::super::resources::resource(graph, name, ResourceType::Buffer, false),
            AccessMode::Read,
        ));
    }
    let mut producer_outputs = Vec::new();
    let mut resolve_inputs = Vec::new();
    let mut resolve_outputs = Vec::new();
    for access in layout.accesses() {
        let id = graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: resource_name(access),
            resource_type: ResourceType::Texture,
            width: Some(access.extent[0]),
            height: Some(access.extent[1]),
            size: Some(access.texture.logical_bytes),
            transient: true,
        });
        if access.writer == ProductionPass::ScreenSurface {
            producer_outputs.push((id, AccessMode::Write));
            if access.sampled_by == Some(ProductionPass::ScreenSurfaceResolve) {
                resolve_inputs.push((id, AccessMode::Read));
            }
        } else {
            resolve_outputs.push((id, AccessMode::Write));
        }
    }
    super::super::assembly::add_pass(
        graph,
        mapped,
        ProductionPass::ScreenSurface,
        raster_inputs,
        producer_outputs,
    );
    super::super::assembly::add_pass(
        graph,
        mapped,
        ProductionPass::ScreenSurfaceResolve,
        resolve_inputs,
        resolve_outputs,
    );
}

/// 检查源写入到解析的依赖，以及直接交给时域消费者的表面输出。
pub(in crate::production::frame_graph) fn validate_postconditions(
    graph: &RenderGraph,
    mapped: &[(PassId, ProductionPass)],
    layout: &AuxiliaryGraphLayout,
) -> Result<(), ProductionGraphError> {
    let find = |kind| {
        mapped
            .iter()
            .find_map(|(id, pass)| (*pass == kind).then_some(*id))
    };
    let producer = find(ProductionPass::ScreenSurface);
    let resolve = find(ProductionPass::ScreenSurfaceResolve);
    let fail =
        || ProductionGraphError::InvalidGraph("辅助producer／解析资源访问后置条件失败".into());
    if !layout.enabled() {
        return if producer.is_none() && resolve.is_none() {
            Ok(())
        } else {
            Err(fail())
        };
    }
    let producer = producer
        .and_then(|id| graph.get_pass(id))
        .ok_or_else(fail)?;
    let resolve = resolve.and_then(|id| graph.get_pass(id)).ok_or_else(fail)?;
    // 未装配 SSAO 的中间图没有辐亮度边。完整图中这两张附件只由 HDR 消费。
    let light = layout
        .split_light
        .filter(|_| find(ProductionPass::ScreenAo).is_some());
    let mut direct = 0;
    for a in layout
        .accesses()
        .iter()
        .filter(|a| a.writer == ProductionPass::ScreenSurface && a.sampled_by.is_none())
    {
        let id = graph
            .resources()
            .find(|r| r.name == resource_name(a))
            .ok_or_else(fail)?
            .id;
        if !producer.outputs.contains(&(id, AccessMode::Write))
            || resolve.inputs.iter().any(|(src, _)| *src == id)
        {
            return Err(fail());
        }
        direct += 1;
    }
    if producer.id.0 >= resolve.id.0
        || producer.outputs.len()
            != resolve.inputs.len()
                + direct
                + light.map_or(0, |_| {
                    if layout.deferred_material.is_some() {
                        4
                    } else {
                        2
                    }
                })
    {
        return Err(fail());
    }
    if let Some(pair) = light {
        let hdr = find(ProductionPass::HdrForward)
            .and_then(|id| graph.get_pass(id))
            .ok_or_else(fail)?;
        for (allocation, bytes) in pair
            .into_iter()
            .chain(layout.deferred_material.into_iter().flatten())
        {
            let name = format!("surface_light_allocation_{allocation}");
            let resource = graph
                .resources()
                .find(|r| r.name == name)
                .ok_or_else(fail)?;
            if resource.size != Some(bytes)
                || !producer.outputs.contains(&(resource.id, AccessMode::Write))
                || !hdr.inputs.contains(&(resource.id, AccessMode::Read))
                || resolve.inputs.contains(&(resource.id, AccessMode::Read))
            {
                return Err(fail());
            }
        }
    }
    for (id, mode) in &resolve.inputs {
        if *mode != AccessMode::Read || !producer.outputs.contains(&(*id, AccessMode::Write)) {
            return Err(fail());
        }
    }
    let expected = layout
        .accesses()
        .iter()
        .filter(|a| a.writer == ProductionPass::ScreenSurfaceResolve)
        .count();
    if resolve.outputs.len() != expected
        || resolve.outputs.iter().any(|(id, mode)| {
            *mode != AccessMode::Write || producer.outputs.iter().any(|(source, _)| source == id)
        })
    {
        return Err(fail());
    }
    Ok(())
}

/// 所有后续消费者用此名字找同一ResourceId，禁止为Resolve结果再导入第二资源。
pub(in crate::production::frame_graph) fn resource_name(
    access: &super::AuxiliaryGraphAccess,
) -> String {
    format!(
        "surface_{:?}_{}_samples{}_format{:?}",
        access.role, access.texture.allocation_id, access.sample_count, access.texture.format
    )
}
