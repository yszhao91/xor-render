//! 校验真实RGBA16F容量及64B分派窗口；不创建任何GPU资源。
use super::*;
use crate::production::ProductionGraphError;
fn invalid() -> ProductionGraphError {
    ProductionGraphError::InvalidGraph("Charlie图容量、分派或绑定身份无效".into())
}
fn texture(t: SheenGraphTexture) -> Result<(), ProductionGraphError> {
    if t.allocation_id == 0
        || t.extent.contains(&0)
        || t.layers == 0
        || t.mip_count == 0
        || t.mip_count > 32
    {
        return Err(invalid());
    }
    let mut bytes = 0u64;
    for mip in 0..t.mip_count {
        let w = (t.extent[0] >> mip).max(1);
        let h = (t.extent[1] >> mip).max(1);
        let row = u64::from(w)
            .checked_mul(u64::from(h))
            .and_then(|v| v.checked_mul(u64::from(t.layers)))
            .and_then(|v| v.checked_mul(8))
            .ok_or_else(invalid)?;
        bytes = bytes.checked_add(row).ok_or_else(invalid)?;
    }
    if bytes != t.logical_bytes {
        return Err(invalid());
    }
    Ok(())
}
pub(super) fn validate(layout: &SheenGraphLayout) -> Result<(), ProductionGraphError> {
    if let Some(samples) = layout.samples {
        for t in samples {
            texture(t)?;
        }
        if samples[0].layers != 6 || samples[1].layers != 1 {
            return Err(invalid());
        }
    }
    if let Some(c) = &layout.cook {
        for t in c.source.into_iter().chain(c.cube).chain([c.energy]) {
            texture(t)?;
        }
        if c.source.is_some_and(|t| t.layers != 6)
            || c.cube.is_some_and(|t| t.layers != 6)
            || c.source.is_some() != c.cube.is_some()
            || c.energy.layers != 1
            || c.parameters.allocation_id == 0
            || c.parameters.logical_bytes < 64
            || c.recipes.is_empty()
        {
            return Err(invalid());
        }
        for r in &c.recipes {
            let t = if r.kind == SheenGraphRecipeKind::Cube {
                c.cube.ok_or_else(invalid)?
            } else {
                c.energy
            };
            if r.mip >= t.mip_count
                || r.face >= t.layers
                || r.groups.contains(&0)
                || r.groups[0].checked_mul(8).is_none()
                || r.groups[1].checked_mul(8).is_none()
                || r.groups[2] != 1
                || r.evaluations == 0
                || u64::from(r.parameter_offset)
                    .checked_add(64)
                    .is_none_or(|end| end > c.parameters.logical_bytes)
                || r.origin[0] >= (t.extent[0] >> r.mip).max(1)
                || r.origin[1] >= (t.extent[1] >> r.mip).max(1)
            {
                return Err(invalid());
            }
        }
    }
    Ok(())
}
