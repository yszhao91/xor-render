//! 悬沙随同一已获准face水通量守恒输运；不使用可能丢质量的反向双线性对流。
use super::{check_cancel, invalid, Grid, Water, DIRECTIONS};
use xor_base::XorResult;
fn transfer(water: &Water, grid: &Grid, source: usize, d: usize, dt: f64) -> f64 {
    if water.depth[source] == 0. {
        return 0.;
    }
    let volume = water.depth[source] * grid.area(source);
    let fraction = dt * water.flux[source][d] / volume;
    water.sediment[source] * grid.area(source) * fraction
}
pub(super) fn apply(
    grid: &Grid,
    water: &mut Water,
    dt: f64,
    cancel: &impl Fn() -> bool,
) -> XorResult<()> {
    for z in 0..grid.height {
        check_cancel(cancel)?;
        for x in 0..grid.width {
            let i = z * grid.width + x;
            let mut leave = 0.;
            let mut arrive = 0.;
            for (d, (dx, dz)) in DIRECTIONS.iter().copied().enumerate() {
                leave += transfer(water, grid, i, d, dt);
                if let Some(n) = grid.neighbor(i, dx, dz) {
                    arrive += transfer(water, grid, n, super::OPPOSITE[d], dt);
                }
            }
            let next = (water.sediment[i] * grid.area(i) - leave + arrive) / grid.area(i);
            if !next.is_finite() || next < 0. {
                return Err(invalid("守恒悬沙输运非法"));
            }
            water.scratch[i] = next;
        }
    }
    for z in 0..grid.height {
        check_cancel(cancel)?;
        let row = z * grid.width..(z + 1) * grid.width;
        water.sediment[row.clone()].copy_from_slice(&water.scratch[row]);
    }
    Ok(())
}
