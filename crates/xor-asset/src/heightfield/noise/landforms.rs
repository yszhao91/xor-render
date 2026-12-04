//! 版本 2 冷地貌：有界域扭曲、山脊混合和谷地走廊；不模拟水流或侵蚀。
use super::{invalid, smooth, value_noise, HeightfieldNoiseRecipe};
use serde::{Deserialize, Serialize};
use xor_base::XorResult;

/// 地貌参数均以整张高度源的归一化 XZ/高度区间表示，与采样分辨率独立。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightfieldLandforms {
    /// 最大归一化坐标偏移，0 至 0.25；零值关闭扭曲。
    pub warp_amplitude: f32,
    /// 扭曲的基频，0.001 至 32；两个独立种子驱动 X/Z。
    pub warp_frequency: f32,
    /// 普通丘陵与山脊噪声的混合量，0 至 1。
    pub ridge_mix: f32,
    /// 山脊锐度指数，1 至 8；不依赖渲染 LOD。
    pub ridge_sharpness: f32,
    /// 可选谷地作者走廊，不代表水网、河水或水利侵蚀结果。
    pub valley: Option<HeightfieldValley>,
}

/// 顺 Z 轴延展的谷地剖面；参数保存在原高度作者配方 sidecar 中。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightfieldValley {
    /// 中心线归一化 X 坐标，0 至 1。
    pub center_x: f32,
    /// 谷地半宽，0.001 至 0.5；剖面两端一、二阶导数连续。
    pub half_width: f32,
    /// 中心线摆幅，0 至 0.25；允许谷地在地图边缘进出。
    pub meander_amplitude: f32,
    /// 沿 Z 的摆动周期数，0 至 16。
    pub meander_cycles: f32,
    /// 谷底在原最小/最大高度之间的比例，0 至 1。
    pub floor_fraction: f32,
    /// 降低至谷底的强度，0 至 1；不抬高已有低地。
    pub strength: f32,
}

impl Default for HeightfieldLandforms {
    fn default() -> Self {
        Self {
            warp_amplitude: 0.07,
            warp_frequency: 2.0,
            ridge_mix: 0.45,
            ridge_sharpness: 2.0,
            valley: None,
        }
    }
}

impl HeightfieldLandforms {
    pub(super) fn validate(&self) -> XorResult<()> {
        for (value, min, max) in [
            (self.warp_amplitude, 0.0, 0.25),
            (self.warp_frequency, 0.001, 32.0),
            (self.ridge_mix, 0.0, 1.0),
            (self.ridge_sharpness, 1.0, 8.0),
        ] {
            check(value, min, max)?;
        }
        if let Some(valley) = &self.valley {
            for (value, min, max) in [
                (valley.center_x, 0.0, 1.0),
                (valley.half_width, 0.001, 0.5),
                (valley.meander_amplitude, 0.0, 0.25),
                (valley.meander_cycles, 0.0, 16.0),
                (valley.floor_fraction, 0.0, 1.0),
                (valley.strength, 0.0, 1.0),
            ] {
                check(value, min, max)?;
            }
        }
        Ok(())
    }

    /// 每样本至多两组八层噪声与两个扭曲采样；只在生成高度源时运行。
    pub(super) fn sample(&self, recipe: &HeightfieldNoiseRecipe, x: f64, z: f64) -> f64 {
        let frequency = f64::from(self.warp_frequency);
        let amplitude = f64::from(self.warp_amplitude);
        let offset = |salt| {
            (value_noise(recipe.seed ^ salt, x * frequency, z * frequency) * 2.0 - 1.0) * amplitude
        };
        let warped = [x + offset(0xa511_e9b3), z + offset(0x63d8_3595)];
        let hills = recipe.fbm(warped[0], warped[1]);
        let ridge = self.ridges(recipe, warped);
        let height = hills + (ridge - hills) * f64::from(self.ridge_mix);
        self.valley
            .as_ref()
            .map_or(height, |valley| valley.carve(recipe.seed, x, z, height))
            .clamp(0.0, 1.0)
    }

    fn ridges(&self, recipe: &HeightfieldNoiseRecipe, point: [f64; 2]) -> f64 {
        let mut frequency = f64::from(recipe.frequency);
        let mut amplitude = 1.0;
        let (mut sum, mut weight) = (0.0, 0.0);
        for octave in 0..recipe.octaves {
            let seed = recipe.seed.wrapping_add(octave.wrapping_mul(0x9e37_79b9));
            let n = value_noise(seed, point[0] * frequency, point[1] * frequency);
            sum += (1.0 - (2.0 * n - 1.0).abs()).powf(f64::from(self.ridge_sharpness)) * amplitude;
            weight += amplitude;
            frequency *= 2.0;
            amplitude *= 0.5;
        }
        sum / weight
    }
}

impl HeightfieldValley {
    fn carve(&self, seed: u32, x: f64, z: f64, height: f64) -> f64 {
        let phase = super::lattice_value(seed ^ 0x3c6e_f372, 0, 0) * std::f64::consts::TAU;
        let center = f64::from(self.center_x)
            + f64::from(self.meander_amplitude)
                * (z * f64::from(self.meander_cycles) * std::f64::consts::TAU + phase).sin();
        let distance = ((x - center).abs() / f64::from(self.half_width)).min(1.0);
        let influence = (1.0 - smooth(distance)) * f64::from(self.strength);
        let floor = f64::from(self.floor_fraction).min(height);
        height + (floor - height) * influence
    }
}

fn check(value: f32, min: f32, max: f32) -> XorResult<()> {
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err(invalid("地貌配方参数必须有限且位于各自允许区间"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
