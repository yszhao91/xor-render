//! 验证两图真实128B冷目录，不把内容行当未来GPU身份。
use super::MaterialGraphLayout;
pub(super) fn valid(layout: &MaterialGraphLayout) -> bool {
    !layout.specular_sampling.windows(2).any(|p| p[0] >= p[1])
        && layout.specular_sampling.iter().all(|row| {
            super::source_mips::valid(&row[24..])
                && row[..4].iter().all(|bits| {
                    let x = f32::from_bits(*bits);
                    x.is_finite() && x > 0.0
                })
                && row[4..20].as_chunks::<8>().0.iter().all(|slot| {
                    slot[3] <= 1
                        && slot[7] == 0
                        && [0, 1, 2, 4, 5, 6]
                            .into_iter()
                            .all(|i| f32::from_bits(slot[i]).is_finite())
                })
                && row[20] <= 1
                && row[21] <= 1
                && row[22] == 0
                && row[23] == 0
        })
}
