//! 单stamp的平滑只读修改前halo，消除扫描方向依赖；物理域只消费入参。
use super::{
    invalid, quantize, TerrainControlBrushMode, TerrainControlBrushRecipe, TerrainControlPayload,
};
use xor_base::XorResult;
pub(super) fn rectangle(
    source: &TerrainControlPayload,
    span: [f32; 2],
    point: [f32; 2],
    radius: f32,
) -> [u32; 4] {
    let axis = |a: usize, count: u32| {
        let grid = |offset: f64| {
            (f64::from(point[a]) + offset / f64::from(span[a])) * f64::from(count - 1)
        };
        [
            grid(-f64::from(radius))
                .floor()
                .clamp(0., f64::from(count - 1)) as u32,
            grid(f64::from(radius))
                .ceil()
                .clamp(0., f64::from(count - 1)) as u32,
        ]
    };
    let x = axis(0, source.width());
    let z = axis(1, source.height());
    [x[0], z[0], x[1], z[1]]
}
pub(super) fn halo(source: &TerrainControlPayload, rect: [u32; 4]) -> [u32; 4] {
    [
        rect[0].saturating_sub(1),
        rect[1].saturating_sub(1),
        (rect[2] + 1).min(source.width() - 1),
        (rect[3] + 1).min(source.height() - 1),
    ]
}
pub(super) fn area(r: [u32; 4]) -> u64 {
    u64::from(r[2] - r[0] + 1) * u64::from(r[3] - r[1] + 1)
}
pub(super) fn stamp(
    values: &mut [u8],
    source: &TerrainControlPayload,
    span: [f32; 2],
    point: [f32; 2],
    rect: [u32; 4],
    recipe: &TerrainControlBrushRecipe,
) -> XorResult<()> {
    let halo = halo(source, rect);
    let halo_width = halo[2] - halo[0] + 1;
    let mut snapshot = Vec::new();
    if recipe.mode == TerrainControlBrushMode::Smooth {
        let bytes = usize::try_from(area(halo) * 4).map_err(|_| invalid("平滑halo容量无效"))?;
        snapshot
            .try_reserve_exact(bytes)
            .map_err(|_| invalid("平滑halo分配失败"))?;
        for z in halo[1]..=halo[3] {
            let start =
                (u64::from(z) * u64::from(source.width()) + u64::from(halo[0])) as usize * 4;
            snapshot.extend_from_slice(&values[start..start + halo_width as usize * 4]);
        }
    }
    let sum = recipe.weights.iter().map(|v| f64::from(*v)).sum::<f64>();
    let target: [f64; 4] = if recipe.mode == TerrainControlBrushMode::Paint {
        std::array::from_fn(|i| {
            if i == 3 {
                f64::from(recipe.coverage)
            } else {
                f64::from(recipe.weights[i]) / sum * f64::from(recipe.coverage)
            }
        })
    } else {
        [0.; 4]
    };
    for z in rect[1]..=rect[3] {
        for x in rect[0]..=rect[2] {
            let dx = (f64::from(x) / f64::from(source.width() - 1) - f64::from(point[0]))
                * f64::from(span[0]);
            let dz = (f64::from(z) / f64::from(source.height() - 1) - f64::from(point[1]))
                * f64::from(span[1]);
            let falloff = 1. - dx.hypot(dz) / f64::from(recipe.radius_m);
            if falloff <= 0. {
                continue;
            }
            let blend = falloff * falloff * (3. - 2. * falloff) * f64::from(recipe.strength);
            let offset = (u64::from(z) * u64::from(source.width()) + u64::from(x)) as usize * 4;
            let old: [f64; 4] = std::array::from_fn(|c| f64::from(values[offset + c]) / 255.);
            let desired = match recipe.mode {
                TerrainControlBrushMode::Paint => target,
                TerrainControlBrushMode::Erase => [0.; 4],
                TerrainControlBrushMode::Smooth => {
                    let mut sum = [0_u32; 4];
                    let mut count = 0;
                    for nz in z.saturating_sub(1)..=(z + 1).min(source.height() - 1) {
                        for nx in x.saturating_sub(1)..=(x + 1).min(source.width() - 1) {
                            let index = (u64::from(nz - halo[1]) * u64::from(halo_width)
                                + u64::from(nx - halo[0]))
                                as usize
                                * 4;
                            for c in 0..4 {
                                sum[c] += u32::from(snapshot[index + c]);
                            }
                            count += 1;
                        }
                    }
                    // 原RGBA整数求和与邻点遍历顺序无关，最后只做一次线性归一。
                    sum.map(|v| f64::from(v) / f64::from(count) / 255.)
                }
            };
            let next = quantize::quantize(std::array::from_fn(|i| {
                old[i] + (desired[i] - old[i]) * blend
            }))?;
            values[offset..offset + 4].copy_from_slice(&next);
        }
    }
    Ok(())
}
