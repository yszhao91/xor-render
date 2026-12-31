//! 验证真实source/结果/Uniform的同版尺寸和资格，不能以配置猜资源。
use super::*;
use crate::production::frame_graph::{
    AuxiliaryGraphFormat as F, AuxiliaryGraphLayout, ProductionGraphError,
};
pub(in crate::production::frame_graph) fn validate(
    layout: &ScreenAoGraphLayout,
    aux: &AuxiliaryGraphLayout,
) -> Result<(), ProductionGraphError> {
    let fail = || ProductionGraphError::InvalidGraph("SSAO目录尺寸、资格或实际票据不一致".into());
    if layout.views.is_empty() {
        return if layout.raw.is_none() && layout.filtered.is_none() && layout.uniform.is_none() {
            Ok(())
        } else {
            Err(fail())
        };
    }
    let [w, h] = layout.extent;
    let bytes = u64::from(w).checked_mul(u64::from(h)).ok_or_else(fail)?;
    if w == 0 || h == 0 || layout.views.len() > 16 {
        return Err(fail());
    }
    let raw = layout.raw.ok_or_else(fail)?;
    let filtered = layout.filtered.ok_or_else(fail)?;
    if raw.allocation_id == filtered.allocation_id {
        return Err(fail());
    }
    for texture in [raw, filtered] {
        if texture.allocation_id == 0
            || texture.logical_bytes != bytes
            || texture.format != F::R8Unorm
        {
            return Err(fail());
        }
        if aux
            .accesses()
            .iter()
            .any(|a| a.texture.allocation_id == texture.allocation_id)
        {
            return Err(fail());
        }
    }
    let uniform = layout.uniform.ok_or_else(fail)?;
    if let Some(extra) = aux.deferred_material {
        let first = aux.split_light.ok_or_else(fail)?;
        if extra[0].0 == extra[1].0 || extra.iter().any(|(id, _)| first.iter().any(|v| v.0 == *id))
        {
            return Err(fail());
        }
    }
    if let Some(pair) = aux.split_light {
        // 同帧两个光照输出在 AO 期间仍存活，不得与任意表面或遮蔽资源别名。
        if !aux.shared_main_depth || pair[0].0 == pair[1].0 {
            return Err(fail());
        }
        for (id, size) in pair
            .into_iter()
            .chain(aux.deferred_material.into_iter().flatten())
        {
            if [
                0,
                raw.allocation_id,
                filtered.allocation_id,
                uniform.allocation_id,
            ]
            .contains(&id)
                || aux.accesses().iter().any(|a| a.texture.allocation_id == id)
                || bytes.checked_mul(16) != Some(size)
            {
                return Err(fail());
            }
        }
    }
    if uniform.allocation_id == raw.allocation_id
        || uniform.allocation_id == filtered.allocation_id
        || aux
            .accesses()
            .iter()
            .any(|a| a.texture.allocation_id == uniform.allocation_id)
    {
        return Err(fail());
    }
    if uniform.allocation_id == 0
        || uniform.stride < 160
        || !uniform.stride.is_multiple_of(16)
        || uniform.logical_bytes < uniform.stride.checked_mul(16).ok_or_else(fail)?
    {
        return Err(fail());
    }
    for (index, view) in layout.views.iter().enumerate() {
        if view.output_slot >= 16
            || view.rect.width == 0
            || view.rect.height == 0
            || view.rect.clipped(w, h) != Some(view.rect)
            || layout.views[..index]
                .iter()
                .any(|v| v.output_slot == view.output_slot)
        {
            return Err(fail());
        }
        let source = aux
            .views()
            .iter()
            .find(|v| v.output_slot == view.output_slot)
            .ok_or_else(fail)?;
        if source.rect != view.rect
            || source.extent != layout.extent
            || !source.requested.depth
            || !source.requested.normal_roughness
            || source.depth.is_none()
            || source.normal_roughness.is_none()
        {
            return Err(fail());
        }
    }
    Ok(())
}
