//! 三槽实际采样所有者的只读帧图描述；数字身份仅在原SceneTable账本内唯一。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialGraphSurfaceSampling {
    /// 原SceneTable凭证id，不能与其他账本裸数字判别同一分配。
    pub allocation_id: u64,
    /// 同一实际176B只读Uniform凭证的收费容量。
    pub logical_bytes: u64,
    /// 同版尾链尺度、实际三槽存在位及作者UV仿射内容。
    pub content: [u32; 44],
}

/// 176B真实descriptor只限SceneTable域；不把跨账本同数值id误作别名。
pub(super) fn valid(layout: &super::MaterialGraphLayout) -> bool {
    let values = &layout.surface_sampling;
    !values
        .windows(2)
        .any(|p| p[0].allocation_id >= p[1].allocation_id)
        && values.iter().all(|v| {
            v.allocation_id != 0
                && super::source_mips::valid(&v.content[32..])
                && v.logical_bytes == 176
                && v.content[6] & !7 == 0
                && v.content[7] == 0
                && v.content[..6]
                    .iter()
                    .all(|b| f32::from_bits(*b).is_finite() && f32::from_bits(*b) > 0.)
                && v.content[8..32].as_chunks::<8>().0.iter().all(|s| {
                    s[3] <= 1
                        && s[7] == 0
                        && [0, 1, 2, 4, 5, 6]
                            .into_iter()
                            .all(|i| f32::from_bits(s[i]).is_finite())
                })
        })
}

#[cfg(test)]
#[path = "surface_sampling_tests.rs"]
mod tests;
