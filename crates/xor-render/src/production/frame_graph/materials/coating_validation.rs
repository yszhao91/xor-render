//! 176B真实采样目录的位域校验，不以CPU语义行冒充精确GPU区间。
use super::MaterialGraphLayout;
pub(super) fn valid(layout: &MaterialGraphLayout) -> bool {
    !layout.coating_sampling.windows(2).any(|p| p[0] >= p[1])
        && layout.coating_sampling.iter().all(|row| {
            super::source_mips::valid(&row[32..])
                && row[7] == 0
                && row[6] & !15 == 0
                && row[6] & 6 != 6
                && (row[6] == 0 || (layout.normal_statistics_bank && row[6] & 1 != 0))
                && row[..6].iter().all(|b| {
                    let v = f32::from_bits(*b);
                    v.is_finite() && v > 0.
                })
                && row[8..32].as_chunks::<8>().0.iter().all(|slot| {
                    slot[3] <= 1
                        && slot[7] <= 1
                        && [0, 1, 2, 4, 5, 6]
                            .into_iter()
                            .all(|i| f32::from_bits(slot[i]).is_finite())
                })
        })
}
