//! 候选flux按源水体积统一限幅，保证非负与控制体积Courant上界<=1。
use super::{check_cancel, invalid, Grid, HeightfieldHydraulicErosion, Water, DIRECTIONS};
use xor_base::XorResult;
const GRAVITY_M_S2: f64 = 9.81;
pub(super) fn flux(
    grid: &Grid,
    water: &mut Water,
    dt: f64,
    cancel: &impl Fn() -> bool,
) -> XorResult<()> {
    for z in 0..grid.height {
        check_cancel(cancel)?;
        for x in 0..grid.width {
            let i = z * grid.width + x;
            let area = grid.area(i);
            let surface = grid.terrain[i] + water.depth[i];
            let mut candidate = [0.; 4];
            for (d, (dx, dz)) in DIRECTIONS.iter().copied().enumerate() {
                if let Some(n) = grid.neighbor(i, dx, dz) {
                    let length = if dx == 0 {
                        grid.spacing[1]
                    } else {
                        grid.spacing[0]
                    };
                    // 两端最小控制面积的1/4作固定虚拟管截面；单位m²，flux单位m³/s。
                    let pipe_area = area.min(grid.area(n)) * 0.25;
                    candidate[d] = (water.flux[i][d]
                        + dt * pipe_area
                            * GRAVITY_M_S2
                            * (surface - grid.terrain[n] - water.depth[n])
                            / length)
                        .max(0.);
                }
            }
            let requested: f64 = candidate.iter().sum();
            let available = if water.depth[i] > 0. {
                (water.depth[i] * area / dt) * (1. - 16. * f64::EPSILON)
            } else {
                0.
            };
            if !requested.is_finite() || !available.is_finite() {
                return Err(invalid("水力候选流量溢出"));
            }
            if requested > available && requested > 0. {
                let scale = (available / requested).next_down().max(0.);
                for value in &mut candidate {
                    *value *= scale;
                }
            }
            // 防有限精度求和上舍入；只缩流量，不夹水/高度或凭空删除质量。
            let out: f64 = candidate.iter().sum();
            if out > available && out > 0. {
                let scale = (available / out).next_down();
                for value in &mut candidate {
                    *value *= scale;
                }
            }
            water.flux[i] = candidate;
        }
    }
    Ok(())
}
pub(super) fn water_and_capacity(
    grid: &Grid,
    water: &mut Water,
    recipe: &HeightfieldHydraulicErosion,
    cancel: &impl Fn() -> bool,
) -> XorResult<()> {
    let dt = f64::from(recipe.timestep_seconds);
    for z in 0..grid.height {
        check_cancel(cancel)?;
        for x in 0..grid.width {
            let i = z * grid.width + x;
            let area = grid.area(i);
            let incoming = [0, 1, 2, 3].map(|d| water.incoming(grid, i, d));
            let outgoing = water.flux[i];
            let leave = dt * outgoing.iter().sum::<f64>();
            let arrive = dt * incoming.iter().sum::<f64>();
            let next = (water.depth[i] * area - leave + arrive) / area;
            if !next.is_finite() || next < 0. {
                return Err(invalid("水力水量更新非法"));
            }
            water.next_depth[i] = next;
            let depth = (water.depth[i] + next) * 0.5;
            let mut speed = 0.;
            if depth > 0. {
                let vx = (incoming[0] - outgoing[0] + outgoing[1] - incoming[1]) * 0.5
                    / (grid.spacing[1] * depth);
                let vz = (incoming[2] - outgoing[2] + outgoing[3] - incoming[3]) * 0.5
                    / (grid.spacing[0] * depth);
                speed = (vx * vx + vz * vz).sqrt();
            }
            // 在旧地表统一求坡度/容量，reaction不会让扫描顺序改变后续邻居坡度。
            let gradient = |negative: usize, positive: usize, spacing: f64| {
                let a = DIRECTIONS[negative];
                let b = DIRECTIONS[positive];
                let low = grid.neighbor(i, a.0, a.1).unwrap_or(i);
                let high = grid.neighbor(i, b.0, b.1).unwrap_or(i);
                let length = spacing * f64::from(u8::from(low != i) + u8::from(high != i));
                (grid.terrain[high] - grid.terrain[low]) / length
            };
            let gx = gradient(0, 1, grid.spacing[0]);
            let gz = gradient(2, 3, grid.spacing[1]);
            let slope = (gx * gx + gz * gz).sqrt();
            let sine = slope / (1. + slope * slope).sqrt();
            let capacity =
                f64::from(recipe.capacity_seconds_per_meter) * sine * speed * water.depth[i];
            if !capacity.is_finite() {
                return Err(invalid("水力输沙容量无法表示"));
            }
            water.scratch[i] = capacity;
        }
    }
    Ok(())
}
