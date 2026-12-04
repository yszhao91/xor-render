//! 对原账本作O(1)保守预检；不是未来整帧计划，不提高任何作者额度。
use crate::production::{ProductionFrameDiagnostics, ProductionRendererConfig};

pub(super) fn unsupported(
    diagnostics: &ProductionFrameDiagnostics,
    config: &ProductionRendererConfig,
    extent: [u32; 2],
    reused: bool,
) -> Option<&'static str> {
    let programs = diagnostics.scene_programs;
    let targets = diagnostics.frame_target_memory;
    let tables = diagnostics.scene_table_buffer_memory;
    if !programs.recorded || !targets.recorded || !tables.recorded {
        return Some("尚无同renderer实际编码账本，暂沿原光线拾取");
    }
    // 首次ID最多8普通+8形变producer及1resolve；只作保守上界，不猜缓存已经存在。
    let extra_pipelines = if reused { 0 } else { 17 };
    if programs
        .prepared_pipelines
        .checked_add(extra_pipelines)
        .is_none_or(|n| n > config.scene_optional_pipeline_limit)
    {
        return Some("原可选程序额度不足以保守容纳对象ID查询");
    }
    let extra_bytes = if reused {
        Some(0)
    } else {
        additional_bytes(diagnostics, config, extent)
    };
    if extra_bytes
        .and_then(|n| targets.live_capacity_bytes.checked_add(n))
        .is_none_or(|n| n > config.target_budget_bytes)
    {
        return Some("原共享目标全部live额度不足以保守容纳对象ID查询");
    }
    None
}

fn additional_bytes(
    d: &ProductionFrameDiagnostics,
    config: &ProductionRendererConfig,
    extent: [u32; 2],
) -> Option<u64> {
    // 允许池无法回用时整个原target重配；ID-only源depth+ID为8*s，resolvedID为4B/px。
    let pixels = u64::from(extent[0]).checked_mul(u64::from(extent[1]))?;
    let per_pixel = u64::from(config.scene_msaa.sample_count())
        .checked_mul(8)?
        .checked_add(4)?;
    let tokens = (d.scene_table_buffer_memory.reference_capacity_bytes / 16)
        .max(d.scene_table_buffer_memory.attribute_capacity_bytes / 144)
        .max(1)
        .checked_mul(4)?;
    d.frame_target_memory
        .current_capacity_bytes
        .checked_add(pixels.checked_mul(per_pixel)?)?
        .checked_add(tokens)
}

pub(super) fn reusable(
    observed: Option<&super::CanvasSurfaceOutputMetadata>,
    submitted: bool,
    diagnostics: &ProductionFrameDiagnostics,
    scene_revision: u64,
    extent: [u32; 2],
) -> bool {
    submitted
        && diagnostics.shared_surface.recorded
        && diagnostics.shared_surface.identity_capacity_bytes != 0
        && observed.is_some_and(|old| {
            old.requested.object_id
                && old.scene_revision == scene_revision
                && old.target_extent == extent
        })
}
