//! 通用导入/噪声载荷同核，独立体积/单步黄金；不以改噪声参数冒充侵蚀。
mod admission;
mod hydraulic;
mod thermal;
use super::super::{HeightfieldLimits, HeightfieldPayload};
use super::*;
fn source(width: u32, height: u32, values: Vec<f32>) -> HeightfieldPayload {
    HeightfieldPayload::from_heights(width, height, values.into(), HeightfieldLimits::default())
        .unwrap()
}
fn run(source: &HeightfieldPayload, recipe: &HeightfieldErosionRecipe) -> HeightfieldErosionResult {
    erode_heightfield(source, recipe, Default::default(), &|| false, |_| {}).unwrap()
}
/// 独立端点梯形面积oracle，不调用工作Grid的area/volume。
fn volume(source: &HeightfieldPayload, spacing: [f32; 2], unit: f32, baseline: f32) -> f64 {
    let w = source.width() as usize;
    let h = source.height() as usize;
    let mut sum = 0.;
    for z in 0..h {
        for x in 0..w {
            let weight_x = if x == 0 || x + 1 == w { 0.5 } else { 1. };
            let weight_z = if z == 0 || z + 1 == h { 0.5 } else { 1. };
            sum += (f64::from(source.heights()[z * w + x]) - f64::from(baseline))
                * f64::from(unit)
                * f64::from(spacing[0])
                * f64::from(spacing[1])
                * weight_x
                * weight_z;
        }
    }
    sum
}
