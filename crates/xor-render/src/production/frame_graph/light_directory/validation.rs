//! 图目录纯校验；所有id均来自同一lighting账本，资源名称不充当owner。
use super::*;
use crate::production::frame_graph::ProductionGraphError;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn validate(views: &[LocalLightDirectoryGraphView]) -> Result<(), ProductionGraphError> {
    let fail = || ProductionGraphError::InvalidGraph("局部灯实际目录身份、容量或分段无效".into());
    if views.len() > 16 {
        return Err(fail());
    }
    let mut slots = BTreeSet::new();
    let mut owners = BTreeMap::new();
    let mut writable = BTreeSet::new();
    for view in views {
        if view.output_slot >= 16
            || !slots.insert(view.output_slot)
            || view.extent.contains(&0)
            || view.words == 0
            || view.words > 128
            || ![0, 32].contains(&view.depth_slices)
            || view.params.capacity_bytes != 160
        {
            return Err(fail());
        }
        let tiles = u64::from(view.extent[0].div_ceil(32)) * u64::from(view.extent[1].div_ceil(32));
        let bitmap = (tiles + u64::from(view.depth_slices))
            .checked_mul(u64::from(view.words))
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(fail)?;
        if bitmap > view.mask.capacity_bytes
            || view.lights.capacity_bytes < u64::from(view.words - 1) * 32 * 64 + 64
        {
            return Err(fail());
        }
        let mut buffers = vec![view.lights, view.mask, view.params];
        if !writable.insert(view.mask.allocation_id) || !writable.insert(view.params.allocation_id)
        {
            return Err(fail());
        }
        if let Some(dir) = view.directory {
            let cells = tiles
                .checked_mul(u64::from(view.depth_slices))
                .ok_or_else(fail)?;
            if cells
                .checked_mul(u64::from(view.words))
                .is_none_or(|n| n > u64::from(u32::MAX))
                || view.depth_slices == 0
                || view.words <= 1
                || dir.bitmap
                    != (LocalLightGraphRange {
                        offset: 0,
                        bytes: bitmap,
                    })
                || dir.headers.offset != bitmap
                || dir.headers.bytes != cells * 16
                || dir.word_ids.offset != bitmap + cells * 16
                || dir.word_ids.bytes == 0
                || dir.word_ids.bytes > cells * u64::from(view.words) * 4
                || dir
                    .word_ids
                    .offset
                    .checked_add(dir.word_ids.bytes)
                    .is_none_or(|end| end > view.mask.capacity_bytes)
                || dir.scratch.capacity_bytes < cells * 8
                || dir.static_uniform.capacity_bytes < 128
                || !writable.insert(dir.scratch.allocation_id)
                || !writable.insert(dir.static_uniform.allocation_id)
            {
                return Err(fail());
            }
            buffers.extend([dir.scratch, dir.static_uniform]);
        }
        for buffer in buffers {
            if buffer.allocation_id == 0
                || buffer.capacity_bytes == 0
                || buffer.capacity_bytes % 4 != 0
            {
                return Err(fail());
            }
            if let Some(previous) = owners.insert(buffer.allocation_id, buffer.capacity_bytes) {
                if previous != buffer.capacity_bytes {
                    return Err(fail());
                }
            }
        }
    }
    // 可写view资源不能与任何共享灯表同分配；同容量数字id也不能掩盖真别名。
    if views
        .iter()
        .any(|v| writable.contains(&v.lights.allocation_id))
    {
        return Err(fail());
    }
    Ok(())
}
