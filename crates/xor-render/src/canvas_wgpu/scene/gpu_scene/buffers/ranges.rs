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
