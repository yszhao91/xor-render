//! 土壤与悬沙等量反向更新；纯水体积不与泥沙体积混成另一个不守恒量。
use super::{
    check_cancel, invalid, Grid, HeightfieldErosionStatistics, HeightfieldHydraulicErosion, Water,
};
use xor_base::XorResult;
pub(super) fn apply(
    grid: &mut Grid,
    water: &mut Water,
    r: &HeightfieldHydraulicErosion,
    stats: &mut HeightfieldErosionStatistics,
    cancel: &impl Fn() -> bool,
) -> XorResult<()> {
    let erosion = 1. - (-f64::from(r.erosion_per_second) * f64::from(r.timestep_seconds)).exp();
    let deposition =
        1. - (-f64::from(r.deposition_per_second) * f64::from(r.timestep_seconds)).exp();
    for z in 0..grid.height {
        check_cancel(cancel)?;
        for x in 0..grid.width {
            let i = z * grid.width + x;
            let capacity = water.scratch[i];
            let sediment = water.sediment[i];
            if capacity > sediment {
                // 初始全局最低高度为不可侵蚀基底；只限制真实供体可用土量。
                let take = ((capacity - sediment) * erosion).min(grid.terrain[i]);
                grid.terrain[i] -= take;
                water.sediment[i] += take;
                stats.record(super::super::stats::Metric::Eroded, take * grid.area(i));
            } else {
                let settle = (sediment - capacity) * deposition;
                grid.terrain[i] += settle;
                water.sediment[i] -= settle;
                stats.record(
                    super::super::stats::Metric::Deposited,
                    settle * grid.area(i),
                );
            }
            if !grid.terrain[i].is_finite()
                || !water.sediment[i].is_finite()
                || grid.terrain[i] < 0.
                || water.sediment[i] < 0.
            {
                return Err(invalid("侵蚀沉积交换非法"));
            }
        }
    }
    Ok(())
}
