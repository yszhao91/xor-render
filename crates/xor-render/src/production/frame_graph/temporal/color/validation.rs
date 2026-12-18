//! 颜色history与主附件共用原target账本；真实ID/容量先于任何GPU业务提交验证。
use super::*;
use crate::production::frame_graph::{self as fg, ProductionGraphError, TemporalGraphBufferUsage};
use std::collections::HashSet;

pub(super) fn invalid(reason: &str) -> ProductionGraphError {
    ProductionGraphError::InvalidGraph(format!("TAA资源：{reason}"))
}

pub(super) fn validate(
    mask: u32,
    input: &[TemporalColorGraphTexture; 4],
    candidate: &[TemporalColorGraphTexture; 4],
    uniform: TemporalGraphBuffer,
) -> Result<(), ProductionGraphError> {
    if mask == 0 || mask >> 16 != 0 {
        return Err(invalid("有效TAA视图必须属于16槽"));
    }
    let extent = input[0].extent;
    let mut ids = HashSet::new();
    let formats = [
        TemporalColorGraphFormat::Rgba16Float,
        TemporalColorGraphFormat::R32Float,
        TemporalColorGraphFormat::R32Uint,
        TemporalColorGraphFormat::R8Unorm,
    ];
    for textures in [input, candidate] {
        for (desc, format) in textures.iter().zip(formats) {
            if desc.allocation_id == 0
                || !ids.insert(desc.allocation_id)
                || desc.extent != extent
                || extent.contains(&0)
                || desc.format != format
                || bytes(extent, format.bytes_per_pixel(), 1) != Some(desc.logical_bytes)
            {
                return Err(invalid(
                    "私有input/candidate必须为不同实际Texture及严格完整尺寸",
                ));
            }
        }
    }
    if uniform.allocation_id == 0
        || !ids.insert(uniform.allocation_id)
        || uniform.usage != TemporalGraphBufferUsage::UniformCopyDestination
        || uniform.logical_bytes < 256 * 16
        || !uniform.logical_bytes.is_multiple_of(256 * 16)
    {
        return Err(invalid("实际256B逐view参数须单独收费且容纳16槽"));
    }
    Ok(())
}

pub(super) fn validate_frame(
    layout: &TemporalColorGraphLayout,
    sources: Option<TemporalColorGraphSources>,
    auxiliary: &fg::AuxiliaryGraphLayout,
    motion: &fg::TemporalGraphLayout,
    samples: u32,
) -> Result<(), ProductionGraphError> {
    let mask = auxiliary
        .views()
        .iter()
        .filter(|v| v.predicted_previous_depth.is_some())
        .fold(0u32, |m, v| m | (1 << v.output_slot));
    if layout.active_view_mask() != mask
        || layout.enabled() != (mask != 0)
        || layout.enabled() != sources.is_some()
    {
        return Err(invalid("颜色目录必须覆盖同版全部预测旧深度视图"));
    }
    let Some(s) = sources else {
        return Ok(());
    };
    if !motion.enabled()
        || layout.active_view_mask() & !motion.active_view_mask() != 0
        || s.extent != layout.inputs()[0].extent
        || s.sample_count != samples
        || !matches!(samples, 1 | 4)
        || auxiliary.views().iter().any(|v| v.extent != s.extent)
    {
        return Err(invalid("Motion、主atlas与颜色目录必须同一有效版本"));
    }
    let required = [
        (s.hdr, fg::AuxiliaryGraphFormat::Rgba16Float, 1),
        (
            s.main_depth,
            fg::AuxiliaryGraphFormat::Depth32Float,
            samples,
        ),
        (s.reactive, fg::AuxiliaryGraphFormat::R8Unorm, 1),
    ];
    let mut ids = layout
        .inputs()
        .iter()
        .chain(layout.candidates())
        .map(|d| d.allocation_id)
        .collect::<HashSet<_>>();
    ids.insert(layout.uniform().expect("enabled uniform").allocation_id);
    for (texture, format, count) in required.into_iter().chain(
        s.reactive_source
            .map(|t| (t, fg::AuxiliaryGraphFormat::R8Unorm, samples)),
    ) {
        if texture.allocation_id == 0
            || !ids.insert(texture.allocation_id)
            || texture.format != format
            || bytes(s.extent, format.bytes_per_pixel(), count) != Some(texture.logical_bytes)
        {
            return Err(invalid("主HDR、深度、Reactive须为独立同尺寸真实allocation"));
        }
    }
    if s.reactive_source.is_some() != (samples > 1) {
        return Err(invalid("MSAA Reactive源和max解析资格不一致"));
    }
    // 所有下列身份都属target；motion两个144B表属scene_table，数字ID允许跨账本重合。
    for id in auxiliary
        .accesses()
        .iter()
        // 只允许同一真实主深度本身在前置Surface写入。历史、解析输出、Reactive等继续独占。
        .filter(|a| {
            !(auxiliary.shared_main_depth
                && a.role == fg::AuxiliaryGraphRole::SourceDepth
                && a.texture == s.main_depth
                && a.sample_count == samples
                && a.extent == s.extent)
        })
        .map(|a| a.texture.allocation_id)
        .chain(auxiliary.source_ids().map(|b| b.allocation_id))
        .chain(motion.buffers().iter().skip(2).map(|b| b.allocation_id))
        .chain(motion.capture_params().map(|b| b.allocation_id))
    {
        if !ids.insert(id) {
            return Err(invalid("颜色私有资源与现有target资源不能别名"));
        }
    }
    Ok(())
}
fn bytes(extent: [u32; 2], pixel: u64, samples: u32) -> Option<u64> {
    u64::from(extent[0])
        .checked_mul(u64::from(extent[1]))?
        .checked_mul(pixel)?
        .checked_mul(u64::from(samples))
}
