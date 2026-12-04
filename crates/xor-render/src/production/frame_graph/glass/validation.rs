//! 只核实际格式、字节、区域与同账本身份；禁止以requested配置猜资源。
use super::*;
use crate::production::frame_graph::{AuxiliaryGraphFormat as F, ProductionGraphError};
fn bad() -> ProductionGraphError {
    ProductionGraphError::InvalidGraph("玻璃实际背景/Uniform目录无效".into())
}
pub(super) fn validate(layout: &GlassGraphLayout) -> Result<(), ProductionGraphError> {
    if layout.views.is_empty() {
        if layout.view_uniform.is_some()
            || layout.draw_uniform.is_some()
            || !layout.sampling.is_empty()
        {
            return Err(bad());
        }
        return Ok(());
    }
    if layout.views.len() > 16 {
        return Err(bad());
    }
    let v = layout.view_uniform.ok_or_else(bad)?;
    let d = layout.draw_uniform.ok_or_else(bad)?;
    if v.allocation_id == 0
        || d.allocation_id == 0
        || v.stride < 32
        || d.stride < 64
        || v.stride
            .checked_mul(layout.views.len() as u64)
            .is_none_or(|n| v.logical_bytes < n)
        || d.logical_bytes < d.stride
    {
        return Err(bad());
    }
    let mut slots = std::collections::HashSet::new();
    let mut targets = std::collections::HashSet::from([v.allocation_id]);
    let mut tables = std::collections::HashSet::from([d.allocation_id]);
    for s in &layout.sampling {
        if s.allocation_id == 0
            || s.logical_bytes != 128
            || s.stride != 128
            || !tables.insert(s.allocation_id)
        {
            return Err(bad());
        }
    }
    for view in &layout.views {
        if view.output_slot >= 16
            || !slots.insert(view.output_slot)
            || view.extent != [view.rect.width, view.rect.height]
            || view.extent.contains(&0)
            || view.color.format != F::Rgba16Float
            || view.depth.format != F::R32Float
        {
            return Err(bad());
        }
        let [mut w, mut h] = view.extent;
        let mut count = 0;
        let mut bytes = 0u64;
        loop {
            bytes = u64::from(w)
                .checked_mul(u64::from(h))
                .and_then(|n| n.checked_mul(8))
                .and_then(|n| n.checked_add(bytes))
                .ok_or_else(bad)?;
            count += 1;
            if w == 1 && h == 1 {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        if count != view.mip_count
            || bytes != view.color.logical_bytes
            || u64::from(view.extent[0])
                .checked_mul(u64::from(view.extent[1]))
                .and_then(|n| n.checked_mul(4))
                .is_none_or(|n| view.depth.logical_bytes != n)
        {
            return Err(bad());
        }
        for t in [view.color, view.depth] {
            if t.allocation_id == 0 || !targets.insert(t.allocation_id) {
                return Err(bad());
            }
        }
    }
    Ok(())
}
pub(super) fn sources(
    layout: &GlassGraphLayout,
    s: Option<GlassGraphSources>,
    samples: u32,
) -> Result<(), ProductionGraphError> {
    if layout.views.is_empty() {
        return if s.is_none() { Ok(()) } else { Err(bad()) };
    }
    let s = s.ok_or_else(bad)?;
    if s.samples != samples
        || s.extent.contains(&0)
        || s.hdr.allocation_id == 0
        || s.depth.allocation_id == 0
        || s.hdr.allocation_id == s.depth.allocation_id
        || s.hdr.format != F::Rgba16Float
        || s.depth.format != F::Depth32Float
        || u64::from(s.extent[0])
            .checked_mul(u64::from(s.extent[1]))
            .and_then(|n| n.checked_mul(8))
            .is_none_or(|n| s.hdr.logical_bytes != n)
        || u64::from(s.extent[0])
            .checked_mul(u64::from(s.extent[1]))
            .and_then(|n| n.checked_mul(4))
            .and_then(|n| n.checked_mul(u64::from(samples)))
            .is_none_or(|n| s.depth.logical_bytes != n)
    {
        return Err(bad());
    }
    for v in &layout.views {
        if v.rect
            .x
            .checked_add(v.rect.width)
            .is_none_or(|x| x > s.extent[0])
            || v.rect
                .y
                .checked_add(v.rect.height)
                .is_none_or(|y| y > s.extent[1])
            || [
                v.color.allocation_id,
                v.depth.allocation_id,
                layout.view_uniform.unwrap().allocation_id,
            ]
            .iter()
            .any(|id| *id == s.hdr.allocation_id || *id == s.depth.allocation_id)
        {
            return Err(bad());
        }
    }
    Ok(())
}
