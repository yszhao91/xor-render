//! 新资源的真实读取和候选捕获；提交前Prelude的旧快照来源不在编码时伪造。
use super::{TemporalGraphBuffer, TemporalGraphLayout};
use crate::production::frame_graph::{self as fg, ProductionGraphError, ProductionPass};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};

pub(in crate::production::frame_graph) struct ImportedTemporal {
    pub raster: Vec<(ResourceId, AccessMode)>,
    candidate: Option<ResourceId>,
    capture_params: Option<ResourceId>,
}

pub(in crate::production::frame_graph) fn import(
    graph: &mut RenderGraph,
    layout: &TemporalGraphLayout,
) -> ImportedTemporal {
    let mut imported = ImportedTemporal {
        raster: Vec::new(),
        candidate: None,
        capture_params: None,
    };
    if !layout.enabled() {
        return imported;
    }
    let owned = layout.buffers();
    imported.candidate = Some(buffer(graph, "candidate", owned[0]));
    for (role, desc) in ["previous_input", "view_uniform"]
        .into_iter()
        .zip(&owned[1..])
    {
        // input由同Context提交协议中的Prelude写入，矩阵同源；不是主图中的虚构旧frame S。
        imported
            .raster
            .push((buffer(graph, role, *desc), AccessMode::Read));
    }
    imported.capture_params = layout
        .capture_params()
        .map(|desc| buffer(graph, "capture_params", desc));
    imported
}

fn buffer(graph: &mut RenderGraph, role: &str, desc: TemporalGraphBuffer) -> ResourceId {
    graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: format!("temporal_{role}_{}", desc.allocation_id),
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(desc.logical_bytes),
        transient: false,
    })
}

pub(in crate::production::frame_graph) fn attach_capture(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    layout: &TemporalGraphLayout,
    imported: &ImportedTemporal,
    color: super::color::access::ColorCapture,
) {
    let Some(candidate) = imported.candidate else {
        return;
    };
    let mut inputs = Vec::new();
    let names: &[&str] = if layout.storage() {
        &[
            "object_transforms",
            "draw_object_refs",
            "object_identity_meta",
        ]
    } else {
        &["temporal_current_instance_attributes"]
    };
    // Current域沿原GRA-02语义读取，不冒充旧/current票据是Full未来owner。
    // 每个新增144B candidate/input与128B参数行仍以上方实际allocation独立完整入图。
    for name in names {
        let existing = graph.resources().find(|r| r.name == *name).map(|r| r.id);
        let id = existing
            .unwrap_or_else(|| fg::resources::resource(graph, name, ResourceType::Buffer, false));
        inputs.push((id, AccessMode::Read));
    }
    let selected = graph
        .resources()
        .find(|r| r.name == "mesh_lod_selected_levels")
        .map(|r| r.id);
    if let Some(selected) = selected {
        inputs.push((selected, AccessMode::Read));
    }
    if let Some(params) = imported.capture_params {
        inputs.push((params, AccessMode::Read));
    }
    inputs.extend(color.inputs);
    let mut outputs = vec![(candidate, AccessMode::Write)];
    outputs.extend(color.outputs);
    // 当前图按PassId声明顺序稳定排序；最后添加，保证真实producer/解析后只捕获一次。
    fg::assembly::add_pass(
        graph,
        mapped,
        ProductionPass::TemporalCapture,
        inputs,
        outputs,
    );
}

pub(in crate::production::frame_graph) fn validate_views(
    layout: &TemporalGraphLayout,
    auxiliary: &fg::AuxiliaryGraphLayout,
) -> Result<(), ProductionGraphError> {
    let mask = auxiliary
        .views()
        .iter()
        .filter(|v| v.requested.motion_vectors)
        .fold(0, |mask, view| mask | (1 << view.output_slot));
    if mask != layout.active_view_mask() || layout.enabled() != (mask != 0) {
        return Err(ProductionGraphError::InvalidGraph(
            "Temporal目录必须覆盖同版全部motion有效视图".into(),
        ));
    }
    let auxiliary_ids = auxiliary
        .accesses()
        .iter()
        .map(|a| a.texture.allocation_id)
        .chain(auxiliary.source_ids().map(|b| b.allocation_id))
        .collect::<std::collections::HashSet<_>>();
    if layout
        .buffers()
        .iter()
        .skip(2)
        .copied()
        .chain(layout.capture_params())
        .any(|b| auxiliary_ids.contains(&b.allocation_id))
    {
        return Err(ProductionGraphError::InvalidGraph(
            "Temporal target参数与辅助附件必须为不同实际allocation".into(),
        ));
    }
    Ok(())
}

pub(in crate::production::frame_graph) fn validate_postconditions(
    graph: &RenderGraph,
    mapped: &[(PassId, ProductionPass)],
    layout: &TemporalGraphLayout,
) -> Result<(), ProductionGraphError> {
    let capture = mapped
        .iter()
        .find(|(_, p)| *p == ProductionPass::TemporalCapture);
    let fail =
        || ProductionGraphError::InvalidGraph("Temporal候选写入或producer顺序合同失败".into());
    if !layout.enabled() {
        return if capture.is_none() {
            Ok(())
        } else {
            Err(fail())
        };
    }
    let capture = capture
        .and_then(|(id, _)| graph.get_pass(*id))
        .ok_or_else(fail)?;
    let candidate = graph
        .resources()
        .find(|r| r.name == format!("temporal_candidate_{}", layout.buffers()[0].allocation_id))
        .ok_or_else(fail)?;
    let mut expected = vec![(candidate.id, AccessMode::Write)];
    for role in ["candidate_depth", "candidate_id", "candidate_reactive"] {
        let prefix = format!("temporal_color_{role}_");
        if let Some(resource) = graph.resources().find(|r| r.name.starts_with(&prefix)) {
            expected.push((resource.id, AccessMode::Write));
        }
    }
    if capture.outputs != expected
        || mapped
            .iter()
            .any(|(id, p)| *p != ProductionPass::TemporalCapture && id.0 >= capture.id.0)
    {
        return Err(fail());
    }
    let surface = mapped
        .iter()
        .find(|(_, p)| *p == ProductionPass::ScreenSurface)
        .and_then(|(id, _)| graph.get_pass(*id))
        .ok_or_else(fail)?;
    for (role, desc) in ["previous_input", "view_uniform"]
        .into_iter()
        .zip(&layout.buffers()[1..])
    {
        let resource = graph
            .resources()
            .find(|r| r.name == format!("temporal_{role}_{}", desc.allocation_id))
            .ok_or_else(fail)?;
        if resource.size != Some(desc.logical_bytes)
            || !surface.inputs.contains(&(resource.id, AccessMode::Read))
        {
            return Err(fail());
        }
    }
    Ok(())
}
