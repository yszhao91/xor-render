//! 纯CPU检查链、连续候选来源与完整base覆盖；不调用Device或创建Buffer。
use super::abi::LodCatalogInput;
use crate::canvas_wgpu::CanvasRenderError;
use std::collections::HashSet;

pub(super) fn validate(input: &LodCatalogInput<'_>) -> Result<u64, CanvasRenderError> {
    let mut chains = HashSet::new();
    for source in input.sources {
        let [first, count, eligible, reserved] = source.levels;
        require(count > 0 && eligible <= 1)?;
        if reserved == 1 {
            // 地形是16接缝模板的完整层目录，不重解释为风误差浮点位型。
            require(count.is_multiple_of(16) && (64..=96).contains(&count))?;
        } else {
            let scale = if reserved == 0 {
                1.0
            } else {
                f32::from_bits(reserved)
            };
            require(scale.is_finite() && scale >= 1.0)?;
        }
        for axis in 0..3 {
            require(
                finite(source.local_min[axis])
                    && finite(source.local_max[axis])
                    && source.local_min[axis] <= source.local_max[axis],
            )?;
        }
        require(source.local_min[3] == 0.0 && source.local_max[3] == 0.0)?;
        let end = first.checked_add(count).ok_or_else(overflow)?;
        require(end as u64 <= input.errors.len() as u64)?;
        if !chains.insert((first, count)) {
            continue;
        }
        let rows = &input.errors[first as usize..end as usize];
        require(rows[0].value[0] == 0.0)?;
        let mut previous = 0.0;
        for row in rows {
            let error = row.value[0];
            require(finite(error) && error >= previous && error >= 0.0)?;
            require(row.value[1..] == [0.0; 3])?;
            previous = error;
        }
    }
    let mut source_end = 0;
    let mut index = 0;
    let mut previous_base = None;
    let mut choice_end = 0;
    let mut candidates = 0_u64;
    while index < input.bins.len() {
        let base = &input.bins[index];
        require(base.sources.start == source_end)?;
        require(base.sources.start < base.sources.end)?;
        require(base.sources.end as u64 <= input.sources.len() as u64)?;
        if let Some(offset) = base.terrain_choice_offset() {
            let source = &input.sources[source_end as usize];
            require(source.levels[3] == 1 && base.sources.len() == 1)?;
            require(previous_base.is_none_or(|previous| base.base_batch >= previous))?;
            let end = offset.checked_add(source.levels[1]).ok_or_else(overflow)?;
            if previous_base == Some(base.base_batch) {
                require(end == choice_end)?;
                require(
                    input.bins[index - 1].terrain_choice_offset() == Some(offset)
                        && input.bins[index - 1].geometry == base.geometry,
                )?;
            } else {
                require(offset == choice_end)?;
                validate_choice_table(input, &base.geometry, offset..end)?;
                choice_end = end;
            }
            candidates = super::layout::add(candidates, 1)?;
            index += 1;
            source_end = base.sources.end;
            previous_base = Some(base.base_batch);
            continue;
        }
        require(base.level == 0)?;
        require(previous_base.is_none_or(|previous| base.base_batch > previous))?;
        let count = input.sources[base.sources.start as usize].levels[1];
        for source in &input.sources[base.sources.start as usize..base.sources.end as usize] {
            require(source.levels[1] == count)?;
        }
        for level in 0..count {
            let first = index;
            while let Some(bin) = input
                .bins
                .get(index)
                .filter(|bin| bin.base_batch == base.base_batch && bin.level == level)
            {
                require(bin.sources == base.sources)?;
                let page = input
                    .pages
                    .get(bin.geometry.page.0 as usize)
                    .ok_or_else(invalid)?;
                for (range, primitive) in [(&bin.geometry.triangles, 3), (&bin.geometry.edges, 2)] {
                    require(range.start <= range.end && range.end <= page.indices)?;
                    require((range.end - range.start).is_multiple_of(primitive))?;
                }
                index += 1;
            }
            require(index > first)?;
            // upper_bound取最后alias，其first/end和route.z/w必须与本level首片段完全相同。
            candidates =
                super::layout::add(candidates, u64::from(base.sources.end - base.sources.start))?;
        }
        source_end = base.sources.end;
        previous_base = Some(base.base_batch);
    }
    require(source_end as u64 == input.sources.len() as u64)?;
    require(choice_end as usize == input.terrain_choices.len())?;
    Ok(candidates)
}

/// 验证一次共享表及常驻批次的管线资格，防止错误路由吞掉非空的面或边。
fn validate_choice_table(
    input: &LodCatalogInput<'_>,
    geometry: &crate::canvas_wgpu::scene::mesh::GeometryDrawAddress,
    range: std::ops::Range<u32>,
) -> Result<(), CanvasRenderError> {
    let page = input
        .pages
        .get(geometry.page.0 as usize)
        .ok_or_else(invalid)?;
    let rows = input
        .terrain_choices
        .get(range.start as usize..range.end as usize)
        .ok_or_else(invalid)?;
    let mut channels = [false; 2];
    for row in rows {
        for (channel, primitive) in [3, 2].into_iter().enumerate() {
            let start = row[channel * 2];
            let count = row[channel * 2 + 1];
            require(
                start
                    .checked_add(count)
                    .is_some_and(|end| end <= page.indices)
                    && count.is_multiple_of(primitive),
            )?;
            channels[channel] |= count > 0;
        }
        require((row[4] == 0 || row[4] < page.vertices) && row[5..] == [0; 3])?;
    }
    require(channels == [!geometry.triangles.is_empty(), !geometry.edges.is_empty()])
}

fn finite(value: f32) -> bool {
    value.is_finite() && value.abs() <= 1.0e12
}

fn require(valid: bool) -> Result<(), CanvasRenderError> {
    if valid { Ok(()) } else { Err(invalid()) }
}

pub(super) fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_lod_catalog".to_owned(),
        reason: "LOD链、来源覆盖或层目录不完整",
    }
}

pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "GPU LOD容量算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}
