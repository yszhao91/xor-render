//! 元数据必须由真实同一M1账本票据给出；不从开关猜allocation。
use super::*;
use std::collections::HashSet;
pub(super) fn validate(
    layout: &OcclusionQueryGraphLayout,
) -> Result<(), crate::production::ProductionGraphError> {
    let fail =
        || super::super::ProductionGraphError::InvalidGraph("M2实际HZB/96B参数目录无效".into());
    let u = layout.uniform.ok_or_else(fail)?;
    if layout.views.is_empty()
        || layout.views.len() > 16
        || u.allocation_id == 0
        || u.stride < 96
        || u.stride % 16 != 0
        || u.stride.checked_mul(16) != Some(u.logical_bytes)
    {
        return Err(fail());
    }
    let mut slots = HashSet::new();
    let mut ordinals = HashSet::new();
    let mut allocations = HashSet::from([u.allocation_id]);
    for v in &layout.views {
        let t = v.source;
        let [w, h] = t.extent;
        if v.output_slot >= 16
            || v.producer_ordinal >= 16
            || !slots.insert(v.output_slot)
            || !ordinals.insert(v.producer_ordinal)
            || t.allocation_id == 0
            || !allocations.insert(t.allocation_id)
            || w == 0
            || h == 0
            || v.rect[2] == 0
            || v.rect[3] == 0
            || v.rect[0].checked_add(v.rect[2]).is_none_or(|x| x > w)
            || v.rect[1].checked_add(v.rect[3]).is_none_or(|y| y > h)
        {
            return Err(fail());
        }
        let mut dim = [w, h];
        let mut bytes = 0u64;
        let mut mips = 0u32;
        loop {
            let level = u64::from(dim[0])
                .checked_mul(u64::from(dim[1]))
                .and_then(|n| n.checked_mul(4))
                .ok_or_else(fail)?;
            bytes = bytes.checked_add(level).ok_or_else(fail)?;
            mips += 1;
            if dim == [1, 1] {
                break;
            }
            dim = dim.map(|n| (n / 2).max(1));
        }
        if mips != t.mip_count || bytes != t.logical_bytes {
            return Err(fail());
        }
    }
    Ok(())
}
