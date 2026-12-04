//! 与原线框转换同序的有界边提取；借原triangle域，不复制整段三角数组。
use crate::canvas_wgpu::CanvasRenderError;

pub(in crate::canvas_wgpu::scene) fn unique_edges_bounded(
    triangles: &[u32],
    max_bytes: u64,
) -> Result<Vec<u32>, CanvasRenderError> {
    let fail = || CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_bounded_edges".into(),
        reason: "有界线框边容量或完整图元无效",
    };
    if !triangles.len().is_multiple_of(3) {
        return Err(fail());
    }
    let pair_bytes = (triangles.len() as u64).checked_mul(8).ok_or_else(fail)?;
    if pair_bytes > max_bytes {
        return Err(fail());
    }
    let mut pairs = Vec::new();
    pairs
        .try_reserve_exact(triangles.len())
        .map_err(|_| fail())?;
    pairs.extend(super::edge_pairs(triangles));
    pairs.sort_unstable();
    pairs.dedup();
    let words = pairs.len().checked_mul(2).ok_or_else(fail)?;
    let working = (pairs.capacity() as u64)
        .checked_mul(8)
        .and_then(|n| n.checked_add(words as u64 * 4))
        .ok_or_else(fail)?;
    if working > max_bytes {
        return Err(fail());
    }
    let mut result = Vec::new();
    result.try_reserve_exact(words).map_err(|_| fail())?;
    let actual = pairs.capacity() as u64 * 8 + result.capacity() as u64 * 4;
    if actual > max_bytes {
        return Err(fail());
    }
    result.extend(pairs.into_iter().flat_map(|(a, b)| [a, b]));
    Ok(result)
}
