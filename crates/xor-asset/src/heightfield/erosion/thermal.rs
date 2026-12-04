//! D8角休止土量搬运：同旧高度求所有flux后一次提交，不用平滑替代侵蚀。
use super::super::payload::invalid;
use super::{
    grid::{allocate, check_cancel, Grid},
    HeightfieldErosionProgress, HeightfieldErosionStatistics, HeightfieldThermalErosion,
};
use xor_base::XorResult;
const DIRECTIONS: [(isize, isize); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];
pub(super) fn run(
    grid: &mut Grid,
    recipe: &HeightfieldThermalErosion,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(HeightfieldErosionProgress),
    stats: &mut HeightfieldErosionStatistics,
) -> XorResult<()> {
    let mut delta = allocate(grid.len(), 0_f64)?;
    let tangent = f64::from(recipe.talus_angle_degrees).to_radians().tan();
    let distances = DIRECTIONS.map(|(x, z)| {
        ((x as f64 * grid.spacing[0]).powi(2) + (z as f64 * grid.spacing[1]).powi(2)).sqrt()
    });
    for iteration in 0..recipe.iterations {
        check_cancel(cancel)?;
        progress(HeightfieldErosionProgress::Thermal {
            iteration,
            total: recipe.iterations,
        });
        for row in delta.chunks_mut(grid.width) {
            check_cancel(cancel)?;
            row.fill(0.);
        }
        for z in 0..grid.height {
            check_cancel(cancel)?;
            for x in 0..grid.width {
                let i = z * grid.width + x;
                let mut excess = [0.; 8];
                for (d, (dx, dz)) in DIRECTIONS.iter().copied().enumerate() {
                    if let Some(n) = grid.neighbor(i, dx, dz) {
                        excess[d] =
                            (grid.terrain[i] - grid.terrain[n] - tangent * distances[d]).max(0.);
                    }
                }
                let sum: f64 = excess.iter().sum();
                if sum == 0. {
                    continue;
                }
                // 每供体最多max_excess/8。边界半/四分面积的邻居面积比总和也<=8，
                // 所以同一Jacobi步不会凭多邻居流入越过全局最大值；土量只借/贷不丢弃。
                let take = excess.iter().copied().fold(0., f64::max)
                    * grid.area(i)
                    * f64::from(recipe.relaxation)
                    / 8.;
                delta[i] -= take;
                stats.record(super::stats::Metric::Thermal, take);
                let mut remaining = take;
                let mut count = excess.iter().filter(|e| **e > 0.).count();
                for (d, (dx, dz)) in DIRECTIONS.iter().copied().enumerate() {
                    if excess[d] == 0. {
                        continue;
                    }
                    count -= 1;
                    let volume = if count == 0 {
                        remaining
                    } else {
                        (take * excess[d] / sum).min(remaining)
                    };
                    let target = grid.neighbor(i, dx, dz).expect("有excess必有原邻居");
                    delta[target] += volume;
                    remaining -= volume;
                }
            }
        }
        for z in 0..grid.height {
            check_cancel(cancel)?;
            for x in 0..grid.width {
                let i = z * grid.width + x;
                let next = grid.terrain[i] + delta[i] / grid.area(i);
                if !next.is_finite() || next < 0. {
                    return Err(invalid("热侵蚀土量更新非法，未发布部分结果"));
                }
                grid.terrain[i] = next;
            }
        }
    }
    Ok(())
}
