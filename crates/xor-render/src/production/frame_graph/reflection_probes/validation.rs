//! 全descriptor与subresource范围在拓扑编译前检查；初始化证明沿原Cook准入值。
use super::*;
use crate::{
    production::frame_graph::{EnvironmentGraphRole, ProductionGraphError},
    AccessMode,
};
pub(super) fn validate(layout: &ReflectionProbeGraphLayout) -> Result<(), ProductionGraphError> {
    let error = |s: &str| ProductionGraphError::InvalidGraph(s.into());
    for r in layout
        .writes
        .iter()
        .chain(&layout.samples)
        .chain(layout.cook.iter().map(|a| &a.resource))
    {
        if r.allocation_id == 0 || r.logical_bytes == 0 {
            return Err(error("Probe图缺真实分配"));
        }
        if r.format == ReflectionProbeGraphFormat::Uniform {
            if !matches!(r.logical_bytes, 64 | 304)
                || r.extent != [1, 1]
                || r.layers != 1
                || r.mip_count != 1
            {
                // Cook slab是多个64B row，主参数严格64或304。
                if r.logical_bytes % 64 != 0
                    || r.extent != [1, 1]
                    || r.layers != 1
                    || r.mip_count != 1
                {
                    return Err(error("Probe Uniform descriptor错误"));
                }
            }
        } else {
            if r.extent.contains(&0)
                || !matches!(r.layers, 1 | 6)
                || r.mip_count == 0
                || r.mip_count > 32 - r.extent[0].max(r.extent[1]).leading_zeros()
            {
                return Err(error("Probe Texture descriptor错误"));
            }
            let bpp = if r.format == ReflectionProbeGraphFormat::Rgba16Float {
                8
            } else {
                16
            };
            let bytes = (0..r.mip_count).try_fold(0u64, |n, m| {
                u64::from((r.extent[0] >> m).max(1))
                    .checked_mul(u64::from((r.extent[1] >> m).max(1)))
                    .and_then(|v| v.checked_mul(r.layers as u64 * bpp))
                    .and_then(|v| n.checked_add(v))
            });
            if bytes != Some(r.logical_bytes) {
                return Err(error("Probe Texture费用不等实际mip descriptor"));
            }
        }
    }
    for a in &layout.cook {
        let r = a.resource;
        let x = &a.access;
        if x.extent.contains(&0) || x.mip >= r.mip_count || x.face.is_some_and(|f| f >= r.layers) {
            return Err(error("Probe recipe子资源错误"));
        }
        let extent = if r.format == ReflectionProbeGraphFormat::Uniform {
            [
                u32::try_from(r.logical_bytes).map_err(|_| error("Probe slab地址范围"))?,
                1,
            ]
        } else {
            [(r.extent[0] >> x.mip).max(1), (r.extent[1] >> x.mip).max(1)]
        };
        if (0..2).any(|i| {
            x.origin[i]
                .checked_add(x.extent[i])
                .is_none_or(|end| end > extent[i])
        }) {
            return Err(error("Probe recipe超descriptor范围"));
        }
        if matches!(x.mode, AccessMode::Read | AccessMode::ReadWrite) && x.initialized_by.is_none()
        {
            return Err(error("Probe recipe未初始化读取"));
        }
        if x.role == EnvironmentGraphRole::RecipeParameters && x.extent != [64, 1] {
            return Err(error("Probe recipe参数必须实际64B窗口"));
        }
    }
    Ok(())
}
