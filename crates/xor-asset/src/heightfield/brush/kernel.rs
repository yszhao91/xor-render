//! 局部圆核及平滑邻域；同一 stamp 只读修改前的局部 halo，避免遍历顺序偏差。
use super::{HeightfieldBrushMode, HeightfieldBrushRecipe, HeightfieldPayload, invalid};
use xor_base::XorResult;

pub(super) fn rectangle(
    source: &HeightfieldPayload,
    size: [f32; 3],
    point: [f32; 2],
    radius: f32,
) -> [u32; 4] {
    let axis = |a: usize, count: u32| {
        let grid = |offset: f64| {
            ((f64::from(point[a]) + offset) / f64::from(size[a * 2]) + 0.5) * f64::from(count - 1)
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

pub(super) fn stamp(
    values: &mut [f32],
    source: &HeightfieldPayload,
    size: [f32; 3],
    point: [f32; 2],
    rect: [u32; 4],
    recipe: &HeightfieldBrushRecipe,
) -> XorResult<()> {
    let width = source.width();
    // 存储高程乘 Y 倍率才是局部 m。转换一次，避免每个采样点重复求商。
    let target = recipe.target_m.map(|h| f64::from(h) / f64::from(size[1]));
    let halo = [
        rect[0].saturating_sub(1),
        rect[1].saturating_sub(1),
        (rect[2] + 1).min(width - 1),
        (rect[3] + 1).min(source.height() - 1),
    ];
    let halo_width = halo[2] - halo[0] + 1;
    let snapshot = if recipe.mode == HeightfieldBrushMode::Smooth {
        let count = (u64::from(halo_width) * u64::from(halo[3] - halo[1] + 1)) as usize;
        let mut copy = Vec::new();
        copy.try_reserve_exact(count)
            .map_err(|_| invalid("笔刷平滑邻域分配失败"))?;
        for z in halo[1]..=halo[3] {
            copy.extend_from_slice(
                &values[(z * width + halo[0]) as usize..=(z * width + halo[2]) as usize],
            );
        }
        copy
    } else {
        Vec::new()
    };
    for z in rect[1]..=rect[3] {
        for x in rect[0]..=rect[2] {
            let dx = (f64::from(x) / f64::from(width - 1) - 0.5) * f64::from(size[0])
                - f64::from(point[0]);
            let dz = (f64::from(z) / f64::from(source.height() - 1) - 0.5) * f64::from(size[2])
                - f64::from(point[1]);
            let t = 1. - dx.hypot(dz) / f64::from(recipe.radius_m);
            if t <= 0. {
                continue;
            }
            let weight = t * t * (3. - 2. * t);
            let i = (z * width + x) as usize;
            let old = f64::from(values[i]);
            let next = match recipe.mode {
                HeightfieldBrushMode::Raise => {
                    old + weight * f64::from(recipe.strength) / f64::from(size[1])
                }
                HeightfieldBrushMode::Lower => {
                    old - weight * f64::from(recipe.strength) / f64::from(size[1])
                }
                HeightfieldBrushMode::Level => {
                    let goal = target.ok_or_else(|| invalid("定标高缺少目标"))?;
                    let amount = weight * f64::from(recipe.strength);
                    // 盖章中心必须能一次精确落到零及负标高，避免大数相减。
                    old * (1. - amount) + goal * amount
                }
                HeightfieldBrushMode::Smooth => {
                    let mut sum = 0.;
                    let mut count = 0;
                    for nz in z.saturating_sub(1)..=(z + 1).min(source.height() - 1) {
                        for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                            sum += f64::from(
                                snapshot[((nz - halo[1]) * halo_width + nx - halo[0]) as usize],
                            );
                            count += 1;
                        }
                    }
                    old + (sum / f64::from(count) - old) * weight * f64::from(recipe.strength)
                }
            } as f32;
            if !next.is_finite() {
                return Err(invalid("笔刷高程超过 FLOAT32 范围"));
            }
            // 零强度及无变化保留原负零位型。
            if next != values[i] {
                values[i] = next;
            }
        }
    }
    Ok(())
}
