//! 四向virtual pipe水量与保守悬沙输运；全程临时冷格，最终只返回原高度源。
mod flow;
mod reaction;
#[cfg(test)]
mod tests;
mod transport;
use super::super::payload::invalid;
use super::{
    grid::{allocate, check_cancel, Grid},
    HeightfieldErosionProgress, HeightfieldErosionStatistics, HeightfieldHydraulicErosion,
};
use xor_base::XorResult;
pub(super) const DIRECTIONS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const OPPOSITE: [usize; 4] = [1, 0, 3, 2];
struct Water {
    depth: Vec<f64>,
    sediment: Vec<f64>,
    flux: Vec<[f64; 4]>,
    next_depth: Vec<f64>,
    scratch: Vec<f64>,
}
impl Water {
    fn new(count: usize) -> XorResult<Self> {
        Ok(Self {
            depth: allocate(count, 0.)?,
            sediment: allocate(count, 0.)?,
            flux: allocate(count, [0.; 4])?,
            next_depth: allocate(count, 0.)?,
            scratch: allocate(count, 0.)?,
        })
    }
    fn incoming(&self, grid: &Grid, i: usize, d: usize) -> f64 {
        let (dx, dz) = DIRECTIONS[d];
        grid.neighbor(i, dx, dz)
            .map_or(0., |n| self.flux[n][OPPOSITE[d]])
    }
}
pub(super) fn run(
    grid: &mut Grid,
    recipe: &HeightfieldHydraulicErosion,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(HeightfieldErosionProgress),
    stats: &mut HeightfieldErosionStatistics,
) -> XorResult<()> {
    let mut water = Water::new(grid.len())?;
    let dt = f64::from(recipe.timestep_seconds);
    let decay = (-f64::from(recipe.evaporation_per_second) * dt).exp();
    let rain = f64::from(recipe.rainfall_m_per_second) * dt;
    for iteration in 0..recipe.iterations {
        check_cancel(cancel)?;
        progress(HeightfieldErosionProgress::Hydraulic {
            iteration,
            total: recipe.iterations,
        });
        for z in 0..grid.height {
            check_cancel(cancel)?;
            for x in 0..grid.width {
                let i = z * grid.width + x;
                water.depth[i] += rain;
                stats.record(super::stats::Metric::Rain, rain * grid.area(i));
            }
        }
        flow::flux(grid, &mut water, dt, cancel)?;
        flow::water_and_capacity(grid, &mut water, recipe, cancel)?;
        reaction::apply(grid, &mut water, recipe, stats, cancel)?;
        transport::apply(grid, &mut water, dt, cancel)?;
        for z in 0..grid.height {
            check_cancel(cancel)?;
            for x in 0..grid.width {
                let i = z * grid.width + x;
                let next = water.next_depth[i] * decay;
                stats.record(
                    super::stats::Metric::Evaporated,
                    (water.next_depth[i] - next) * grid.area(i),
                );
                water.depth[i] = next;
            }
        }
    }
    stats.water_remaining_m3 = grid.volume(&water.depth);
    stats.water_balance_error_m3 =
        stats.rainfall_m3 - stats.evaporated_m3 - stats.water_remaining_m3;
    // 首域交付干高度图，不偷删最终悬沙：全部回沉到其当前所在控制体积。
    for z in 0..grid.height {
        check_cancel(cancel)?;
        for x in 0..grid.width {
            let i = z * grid.width + x;
            stats.record(
                super::stats::Metric::Settled,
                water.sediment[i] * grid.area(i),
            );
            grid.terrain[i] += water.sediment[i];
            if !grid.terrain[i].is_finite() {
                return Err(invalid("侵蚀最终沉积无法表示"));
            }
        }
    }
    Ok(())
}
