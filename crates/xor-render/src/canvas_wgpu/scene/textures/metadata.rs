//! 同一次纹理Revision的冷质量投影；共用原key目录，不增加平行HashMap。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::canvas_wgpu) struct TextureSamplingMetadata {
    pub(in crate::canvas_wgpu) scale: [f32; 2],
    /// 作者width/height/mipCount与当前View首层；全部为整数。
    pub(in crate::canvas_wgpu) source_mips: [u32; 4],
}

/// 冷目录净增量是每来源16B，检查usize上界后才申请原HashMap容量；这不是GPU收费。
pub(super) fn directory(
    count: usize,
) -> Result<
    std::collections::HashMap<String, TextureSamplingMetadata>,
    crate::canvas_wgpu::CanvasRenderError,
> {
    shape_bytes(count)
        .ok_or(crate::canvas_wgpu::CanvasRenderError::TextureResourceCapacityOverflow)?;
    let mut map = std::collections::HashMap::new();
    map.try_reserve(count)
        .map_err(|_| crate::canvas_wgpu::CanvasRenderError::TextureResourceCapacityOverflow)?;
    Ok(map)
}
fn shape_bytes(count: usize) -> Option<(usize, usize)> {
    Some((
        count.checked_mul(std::mem::size_of::<(String, TextureSamplingMetadata)>())?,
        count.checked_mul(16)?,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cold_shape_has_one_key_per_source_exact_sixteen_extra_bytes_and_checked_overflow() {
        assert_eq!(
            shape_bytes(7),
            Some((
                7 * std::mem::size_of::<(String, TextureSamplingMetadata)>(),
                112
            ))
        );
        assert_eq!(shape_bytes(usize::MAX), None);
        assert!(directory(usize::MAX).is_err());
        let map = directory(4).unwrap();
        assert!(map.capacity() >= 4);
        assert_eq!(map.len(), 0);
    }
}
