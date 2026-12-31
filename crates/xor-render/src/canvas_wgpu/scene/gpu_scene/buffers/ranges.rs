//! 精确相邻脏区合并；不扩大材质、对象或空间补丁范围。
use std::ops::Range;
pub(in crate::canvas_wgpu::scene::gpu_scene) fn ranges(
    indices: impl Iterator<Item = usize>,
) -> Vec<Range<usize>> {
    let mut result: Vec<Range<usize>> = Vec::new();
    for index in indices {
        if let Some(last) = result.last_mut().filter(|range| range.end == index) {
            last.end += 1;
        } else {
            result.push(index..index + 1);
        }
    }
    result
}

/// 变换、外观、元数据按对象槽升序上传。同一槽写多张表只计一次。
pub(in crate::canvas_wgpu::scene::gpu_scene) fn updated_objects(
    mut tables: [&[Range<usize>]; 3],
) -> usize {
    let (mut count, mut end) = (0_usize, 0_usize);
    while let Some(table) = tables
        .iter_mut()
        .filter(|rows| !rows.is_empty())
        .min_by_key(|rows| rows[0].start)
    {
        let range = &table[0];
        // 此前覆盖到 end（不含），只计本段超出的部分，跳过段间空洞。
        count += range.end.saturating_sub(end.max(range.start));
        end = end.max(range.end);
        *table = &table[1..];
    }
    count
}

/// 已验证且按槽号排序的唯一写入。计划和提交共享同一批精确区间。
pub(in crate::canvas_wgpu::scene::gpu_scene) struct TablePatch<T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) writes: Vec<(usize, T)>,
    pub(in crate::canvas_wgpu::scene::gpu_scene) ranges: Vec<Range<usize>>,
}

impl<T> TablePatch<T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) fn new(writes: Vec<(usize, T)>) -> Self {
        let ranges = ranges(writes.iter().map(|(slot, _)| *slot));
        Self { writes, ranges }
    }

    /// 预算和实际编码必须使用同一个 Scatter 分界，设备仍可回退到 Copy。
    pub(in crate::canvas_wgpu::scene::gpu_scene) fn scatter_candidate(&self) -> bool {
        self.ranges.len() >= 256
    }
}
