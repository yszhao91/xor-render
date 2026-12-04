//! 原高度源的只读冷求解与一次f32打包；取消/错误没有部分高度或文件发布。
use super::super::{payload::invalid, HeightfieldPayload};
use super::{
    grid::{allocate, check_cancel, compensated, Grid},
    HeightfieldErosionLimits, HeightfieldErosionPlan, HeightfieldErosionProgress,
    HeightfieldErosionRecipe, HeightfieldErosionResult, HeightfieldErosionStatistics,
};
use xor_base::XorResult;
/// 通用噪声/导入高度均借同一源；progress只报真实阶段，所有来源与最终派生高度不可变。
pub fn erode_heightfield(
    source: &HeightfieldPayload,
    recipe: &HeightfieldErosionRecipe,
    limits: HeightfieldErosionLimits,
    cancel: &impl Fn() -> bool,
    mut progress: impl FnMut(HeightfieldErosionProgress),
) -> XorResult<HeightfieldErosionResult> {
    check_cancel(cancel)?;
    let plan = HeightfieldErosionPlan::new(source, recipe, limits)?;
    let mut grid = Grid::new(
        source,
        recipe.sample_spacing_m,
        recipe.height_unit_m,
        cancel,
    )?;
    let mut stats = HeightfieldErosionStatistics {
        soil_initial_m3: grid.volume(&grid.terrain),
        ..Default::default()
    };
    if let Some(thermal) = &recipe.thermal {
        super::thermal::run(&mut grid, thermal, cancel, &mut progress, &mut stats)?;
    }
    if let Some(hydraulic) = &recipe.hydraulic {
        super::hydraulic::run(&mut grid, hydraulic, cancel, &mut progress, &mut stats)?;
    }
    check_cancel(cancel)?;
    progress(HeightfieldErosionProgress::Packing);
    stats.soil_final_f64_m3 = grid.volume(&grid.terrain);
    stats.soil_balance_error_m3 = stats.soil_final_f64_m3 - stats.soil_initial_m3;
    let iterations = recipe.thermal.as_ref().map_or(0, |t| t.iterations)
        + recipe.hydraulic.as_ref().map_or(0, |h| h.iterations);
    // 每步有限邻居/算术误差传播上界gamma_n；Kahan量账不按地图N放大成百分比容忍。
    let operations = 128. * f64::from(iterations) + 32.;
    let gamma = operations * f64::EPSILON / (1. - operations * f64::EPSILON);
    if stats.soil_balance_error_m3.abs() > gamma * stats.soil_initial_m3.max(1.) {
        return Err(invalid("侵蚀土量平衡超出有限精度界"));
    }
    if stats.water_balance_error_m3.abs() > gamma * stats.rainfall_m3.max(1.) {
        return Err(invalid("侵蚀雨水/蒸发量平衡超出有限精度界"));
    }
    let mut values = allocate(source.heights().len(), 0_f32)?;
    for z in 0..grid.height {
        check_cancel(cancel)?;
        for x in 0..grid.width {
            let i = z * grid.width + x;
            let unrounded = grid.baseline + grid.terrain[i] / grid.height_unit;
            let mut encoded = unrounded as f32;
            if !encoded.is_finite() {
                return Err(invalid("侵蚀最终FLOAT32高度无法表示"));
            }
            // 数值未变时保留原源负零位型；不把-0悄然改成+0制造伪变更。
            if encoded == source.heights()[i] {
                encoded = source.heights()[i];
            }
            values[i] = encoded;
            stats.changed_samples += u64::from(encoded.to_bits() != source.heights()[i].to_bits());
            let value = f64::from(encoded);
            let higher = if encoded.next_up().is_finite() {
                f64::from(encoded.next_up()) - value
            } else {
                0.
            };
            let lower = if encoded.next_down().is_finite() {
                value - f64::from(encoded.next_down())
            } else {
                0.
            };
            let half_ulp = higher.max(lower) * 0.5;
            let error = (half_ulp * grid.height_unit
                + f64::EPSILON
                    * (grid.terrain[i].abs() + (grid.baseline * grid.height_unit).abs())
                    * 16.)
                * grid.area(i);
            stats.f32_quantization_bound_m3 += error;
        }
    }
    stats.soil_final_f32_m3 = compensated(
        values
            .iter()
            .enumerate()
            .map(|(i, v)| (f64::from(*v) - grid.baseline) * grid.height_unit * grid.area(i)),
    );
    if (stats.soil_final_f32_m3 - stats.soil_final_f64_m3).abs()
        > stats.f32_quantization_bound_m3 + gamma * stats.soil_initial_m3.max(1.)
    {
        return Err(invalid("侵蚀FLOAT32量化超出逐样本ULP界"));
    }
    stats.min_height = values.iter().copied().fold(f32::INFINITY, f32::min);
    stats.max_height = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    check_cancel(cancel)?;
    let payload = HeightfieldPayload::from_heights(
        source.width(),
        source.height(),
        values.into(),
        limits.heightfield,
    )?;
    check_cancel(cancel)?;
    Ok(HeightfieldErosionResult {
        payload,
        statistics: stats,
        plan,
    })
}
