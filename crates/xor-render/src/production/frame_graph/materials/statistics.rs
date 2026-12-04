//! 作者key/修订与两同尾RGBA16F统计plane的独立图描述，不伪造作者纹理名或分配ID。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialGraphNormalMoment {
    pub texture_key: String,
    pub texture_revision: u64,
    pub first_source_mip: u32,
    pub extent: [u32; 2],
    pub mip_count: u32,
    pub moments_digest: [u8; 32],
}
impl MaterialGraphNormalMoment {
    /// 每个真实RGBA16Float plane逐层8B/texel；配对总费用是此值的两倍。
    pub fn logical_plane_bytes(&self) -> Option<u64> {
        let largest = self.extent[0].max(self.extent[1]);
        if self.extent.contains(&0)
            || self.mip_count == 0
            || self.mip_count > u32::BITS - largest.leading_zeros()
        {
            return None;
        }
        (0..self.mip_count).try_fold(0u64, |total, level| {
            let w = u64::from(self.extent[0].checked_shr(level)?.max(1));
            let h = u64::from(self.extent[1].checked_shr(level)?.max(1));
            total.checked_add(w.checked_mul(h)?.checked_mul(8)?)
        })
    }
}
pub(super) fn validate(layout: &super::MaterialGraphLayout) -> bool {
    layout
        .normal_statistics
        .windows(2)
        .all(|p| p[0].texture_key < p[1].texture_key)
        && (!layout.normal_statistics_bank || layout.fallback_bank)
        && (layout.normal_statistics_bank || layout.normal_statistics.is_empty())
        && layout.normal_statistics.iter().all(|stat| {
            layout
                .textures
                .binary_search_by(|t| t.key.cmp(&stat.texture_key))
                .ok()
                .is_some_and(|slot| {
                    let author = &layout.textures[slot];
                    stat.texture_revision == author.source_revision
                        && stat.first_source_mip == author.first_source_mip
                        && stat.extent == author.extent
                        && stat.mip_count == author.mip_count
                        && stat.logical_plane_bytes().is_some()
                })
        })
}
