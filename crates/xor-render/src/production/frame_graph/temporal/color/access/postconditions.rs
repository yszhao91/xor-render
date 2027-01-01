//! 验证新Pass确实使用同一主图和Surface资源，颜色候选成为唯一Bloom/Tone来源。
use super::*;
use crate::production::frame_graph::ProductionGraphError;
pub(in crate::production::frame_graph) fn validate_postconditions(
    graph: &RenderGraph,
    mapped: &[(PassId, ProductionPass)],
    layout: &TemporalColorGraphLayout,
    sources: Option<TemporalColorGraphSources>,
) -> Result<(), ProductionGraphError> {
    let pass = |kind| {
        mapped
            .iter()
            .find(|(_, p)| *p == kind)
            .and_then(|(id, _)| graph.get_pass(*id))
    };
    let fail =
        || ProductionGraphError::InvalidGraph("TAA真实资源读写、捕获或后处理来源合同失败".into());
    if !layout.enabled() {
        return if [
            ProductionPass::CloudTrace,
            ProductionPass::TemporalAa,
            ProductionPass::TemporalReactive,
            ProductionPass::TemporalReactiveResolve,
        ]
        .into_iter()
        .all(|p| pass(p).is_none())
        {
            Ok(())
        } else {
            Err(fail())
        };
    }
    let s = sources.ok_or_else(fail)?;
    let aa = pass(ProductionPass::TemporalAa).ok_or_else(fail)?;
    let reactive = pass(ProductionPass::TemporalReactive).ok_or_else(fail)?;
    let hdr = pass(ProductionPass::HdrForward).ok_or_else(fail)?;
    let capture = pass(ProductionPass::TemporalCapture).ok_or_else(fail)?;
    let find = |name: String| {
        graph
            .resources()
            .find(|r| r.name == name)
            .map(|r| r.id)
            .ok_or_else(fail)
    };
    let color = find(format!(
        "temporal_color_candidate_color_{}",
        layout.candidates()[0].allocation_id
    ))?;
    let mut scratch = color;
    if let Some([old, now]) = layout.transport {
        let trace = pass(ProductionPass::CloudTrace).ok_or_else(fail)?;
        let input = find(format!("temporal_color_cloud_input_{}", old.allocation_id))?;
        let late = find(format!(
            "temporal_color_uniform_{}",
            layout.uniform().ok_or_else(fail)?.allocation_id
        ))?;
        scratch = find(format!("temporal_color_cloud_output_{}", now.allocation_id))?;
        if !trace.inputs.contains(&(input, AccessMode::Read))
            || !trace.inputs.contains(&(late, AccessMode::Read))
            || old.extent != now.extent
            || old.allocation_id == now.allocation_id
        {
            return Err(fail());
        }
    }
    match pass(ProductionPass::CloudTrace) {
        Some(trace)
            if layout.clouds
                && trace.id.0 < hdr.id.0
                && trace.outputs == vec![(scratch, AccessMode::Write)]
                && hdr.inputs.contains(&(scratch, AccessMode::Read)) => {}
        None if !layout.clouds => {}
        _ => return Err(fail()),
    }
    let hdr_resource = find(format!("hdr_scene_allocation_{}", s.hdr.allocation_id))?;
    let depth_resource = find(format!(
        "{}_allocation_{}",
        if s.sample_count > 1 {
            "scene_depth_msaa"
        } else {
            "scene_depth"
        },
        s.main_depth.allocation_id
    ))?;
    if aa.outputs != vec![(color, AccessMode::Write)]
        || !hdr.outputs.contains(&(hdr_resource, AccessMode::Write))
        || !aa.inputs.contains(&(hdr_resource, AccessMode::Read))
        || !reactive
            .inputs
            .contains(&(depth_resource, AccessMode::Read))
        || hdr.id.0 >= reactive.id.0
        || reactive.id.0 >= aa.id.0
        || aa.id.0 >= capture.id.0
    {
        return Err(fail());
    }
    let reactive_id = find(format!(
        "temporal_color_reactive_{}",
        s.reactive.allocation_id
    ))?;
    if !aa.inputs.contains(&(reactive_id, AccessMode::Read))
        || !capture.inputs.contains(&(reactive_id, AccessMode::Read))
    {
        return Err(fail());
    }
    if let Some(source) = s.reactive_source {
        let source_id = find(format!(
            "temporal_color_reactive_source_{}",
            source.allocation_id
        ))?;
        let resolve = pass(ProductionPass::TemporalReactiveResolve).ok_or_else(fail)?;
        if reactive.outputs != vec![(source_id, AccessMode::Write)]
            || resolve.inputs != vec![(source_id, AccessMode::Read)]
            || resolve.outputs != vec![(reactive_id, AccessMode::Write)]
            || resolve.id.0 >= aa.id.0
        {
            return Err(fail());
        }
    } else if reactive.outputs != vec![(reactive_id, AccessMode::Write)]
        || pass(ProductionPass::TemporalReactiveResolve).is_some()
    {
        return Err(fail());
    }
    for (role, desc) in ["input_color", "input_depth", "input_id", "input_reactive"]
        .into_iter()
        .zip(layout.inputs())
    {
        let id = find(format!("temporal_color_{role}_{}", desc.allocation_id))?;
        if !aa.inputs.contains(&(id, AccessMode::Read)) {
            return Err(fail());
        }
    }
    for (role, desc) in ["candidate_depth", "candidate_id", "candidate_reactive"]
        .into_iter()
        .zip(&layout.candidates()[1..])
    {
        let id = find(format!("temporal_color_{role}_{}", desc.allocation_id))?;
        if !capture.outputs.contains(&(id, AccessMode::Write)) {
            return Err(fail());
        }
    }
    // Scene作者Pass位于TAA之后；history仍引用上述pre-post候选，显示链读实际Post输出。
    let final_color = if let Some(post) = pass(ProductionPass::AuthorScenePost) {
        if !post.inputs.contains(&(color, AccessMode::Read)) || post.outputs.len() != 1 {
            return Err(fail());
        }
        post.outputs[0].0
    } else {
        color
    };
    for kind in [
        ProductionPass::BloomExtract,
        ProductionPass::Tonemap,
        ProductionPass::SpatialAa,
    ] {
        if let Some(p) = pass(kind) {
            if !p.inputs.contains(&(final_color, AccessMode::Read))
                || p.inputs.contains(&(hdr_resource, AccessMode::Read))
            {
                return Err(fail());
            }
        }
    }
    Ok(())
}
