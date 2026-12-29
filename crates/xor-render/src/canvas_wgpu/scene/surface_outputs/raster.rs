//! Opaque/Mask的内建完整四槽与作者真实槽，共用同一Shader/布局和PSO创建核。
use super::super::ScenePipelines;
use super::programs::{CoveragePipelines, SurfaceProducerProgram};
use crate::canvas::CanvasAuxiliaryOutputs;
use std::sync::Arc;
mod authored;
mod build;
mod compact;
#[cfg(debug_assertions)]
mod cost;
mod coverage;
mod replay;
mod slots;
mod terrain;
#[cfg(all(test, debug_assertions))]
pub(in crate::canvas_wgpu::scene) use terrain::guard_terrain_inputs;
#[cfg(all(test, debug_assertions))]
pub(in crate::canvas_wgpu::scene) use terrain::observe as observe_terrain;
mod visibility;
pub(super) use authored::{create_author, create_author_with_wind};
use build::RasterBuild;

pub(super) struct RasterRequest<'a> {
    pub outputs: CanvasAuxiliaryOutputs,
    pub temporal_aa: bool,
    pub identity_layout: Option<Arc<wgpu::BindGroupLayout>>,
    pub dynamic: bool,
    pub wind: bool,
    pub author: Option<&'a super::author::SurfaceAuthorDescriptor>,
    pub controlled: bool,
}
pub(super) fn coverage_enabled(
    p: &ScenePipelines,
    outputs: CanvasAuxiliaryOutputs,
    taa: bool,
) -> bool {
    super::super::split_light::active(p, outputs, taa)
        && p.split.as_ref().is_some_and(|s| s.covered || s.wind_ids)
}
pub(super) fn create_bare(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    request: RasterRequest<'_>,
) -> Result<SurfaceProducerProgram, crate::canvas_wgpu::CanvasRenderError> {
    let depth = request.wind && coverage_enabled(pipelines, request.outputs, request.temporal_aa);
    let terrain_depth = !request.wind
        && !request.dynamic
        && super::super::split_light::kernel::selected().visible
        && super::super::split_light::direct_history(
            pipelines,
            request.outputs,
            request.temporal_aa,
        );
    let build = RasterBuild::new(device, pipelines, request)?;
    let create = |visible, depth, filter| {
        build
            .variants(device, visible, 0b1111, depth, filter)
            .map(|p| p.expect("内建完整四槽"))
    };
    let direct = create(false, false, false);
    let visible = pipelines
        .visible
        .as_ref()
        .map(|_| create(true, false, false));
    let variants = |filter: bool| CoveragePipelines {
        direct: create(false, !filter, filter),
        visible: pipelines
            .visible
            .as_ref()
            .map(|_| create(true, !filter, filter)),
    };
    let coverage = (depth || terrain_depth).then(|| variants(false));
    let winner = (depth
        && pipelines
            .split
            .as_ref()
            .is_some_and(|p| p.filter_wind || p.compact_wind))
    .then(|| variants(true));
    Ok(SurfaceProducerProgram {
        coverage,
        winner,
        native_lines: None,
        author_demand: None,
        passthrough: Default::default(),
        specialized: Default::default(),
        outputs: build.outputs,
        direct,
        visible,
        identity_layout: build.identity_layout,
        empty_identity: build.empty_identity,
        motion_layout: build.motion_layout,
    })
}

pub(super) type AuthoredSlots = [Option<(wgpu::RenderPipeline, Option<wgpu::RenderPipeline>)>; 4];

/// 一组作者缺槽共用一次Shader与每角色布局，返回的None没有伪造或重复句柄。
pub(super) fn create_authored_slots(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    request: RasterRequest<'_>,
    mask: u8,
) -> Result<AuthoredSlots, crate::canvas_wgpu::CanvasRenderError> {
    assert_eq!(mask & !0b1111, 0, "作者AOV掩码只允许原四槽");
    if mask == 0 {
        return Ok(std::array::from_fn(|_| None));
    }
    let build = RasterBuild::new(device, pipelines, request)?;
    let mut direct = build.variants(device, false, mask, false, false);
    let mut visible = pipelines
        .visible
        .as_ref()
        .map(|_| build.variants(device, true, mask, false, false));
    Ok(std::array::from_fn(|index| {
        direct[index].take().map(|pipeline| {
            (
                pipeline,
                visible.as_mut().and_then(|slots| slots[index].take()),
            )
        })
    }))
}
pub(super) fn target(format: wgpu::TextureFormat) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    }
}
