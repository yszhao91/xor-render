//! 有界、可重现的五次平滑值噪声 fBm；结果只进入既有 FLOAT32 高度源。
use super::{payload::invalid, HeightfieldLimits, HeightfieldPayload};
use serde::{Deserialize, Serialize};
use xor_base::XorResult;
mod landforms;
pub use landforms::{HeightfieldLandforms, HeightfieldValley};

/// 通用随机高度作者配方；版本 1 固定倍频 2、振幅衰减 0.5 和格点哈希。
///
/// 频率描述整张图归一化 XZ 范围内的基频周期数，与输出分辨率独立。
/// 这是值噪声而非 Perlin 梯度噪声；不提供侵蚀、无缝平铺或无限世界分块。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightfieldNoiseRecipe {
    /// 算法与参数语义版本：1 为原 fBm，2 为显式地貌配方。
    pub version: u32,
    /// 显式随机种子，不依赖进程随机状态或时间。
    pub seed: u32,
    /// X/Z 采样数量，每轴 3 至 2049。
    pub resolution: [u32; 2],
    /// 基频，合法范围 0.001 至 128。
    pub frequency: f32,
    /// 叠加层数，合法范围 1 至 8。
    pub octaves: u32,
    /// 输出有符号高度下界，与地形 Actor 的 Y 缩放组合使用。
    pub min_height: f32,
    /// 输出有符号高度上界；允许等于下界以创建常量高度。
    pub max_height: f32,
    /// 版本 2 的冷作者地貌；版本 1 必须省略，不悄然改变旧来源身份。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landforms: Option<HeightfieldLandforms>,
}

impl Default for HeightfieldNoiseRecipe {
    fn default() -> Self {
        Self {
            version: 1,
            seed: 811,
            resolution: [129, 129],
            frequency: 4.0,
            octaves: 4,
            min_height: -0.2,
            max_height: 0.6,
            landforms: None,
        }
    }
}

impl HeightfieldNoiseRecipe {
    /// 在分配前检查版本、分辨率、工作量和有限高度；失败时不产生载荷。
    pub fn validate(&self) -> XorResult<()> {
        match (self.version, &self.landforms) {
            (1, None) => {}
            (2, Some(landforms)) => landforms.validate()?,
            _ => return Err(invalid("高度配方版本与地貌参数不匹配")),
        }
        if self.resolution.iter().any(|n| !(3..=2049).contains(n))
            || u64::from(self.resolution[0]) * u64::from(self.resolution[1]) > 4_198_401
        {
            return Err(invalid("随机高度分辨率或采样总数超过限额"));
        }
        if !self.frequency.is_finite()
            || !(0.001..=128.0).contains(&self.frequency)
            || !(1..=8).contains(&self.octaves)
        {
            return Err(invalid("随机高度频率或叠加层数无效"));
        }
        if !self.min_height.is_finite()
            || !self.max_height.is_finite()
            || self.min_height < -1_000_000.0
            || self.max_height > 1_000_000.0
            || self.min_height > self.max_height
        {
            return Err(invalid("随机高度范围必须有限、有序且位于正负百万内"));
        }
        Ok(())
    }

    /// 一次生成行优先采样的 canonical 高度源；非法参数或分配失败返回错误。
    ///
    /// Vec 转不可变 Arc 时按两份逻辑高度峰值预检，不保留另一份渲染高度状态。
    pub fn generate(&self) -> XorResult<HeightfieldPayload> {
        self.generate_cancellable(&|| false, |_, _| {})
    }

    /// 原V1/V2逐样本公式与位序不变；冷作者任务按行取消，不把部分源交给消费者。
    pub fn generate_cancellable(
        &self,
        cancel: &impl Fn() -> bool,
        mut row_done: impl FnMut(u32, u32),
    ) -> XorResult<HeightfieldPayload> {
        self.validate()?;
        if cancel() {
            return Err(invalid("随机高度创建已取消"));
        }
        let [width, height] = self.resolution;
        let limits = HeightfieldLimits::default();
        let bytes = limits.checked_bytes(width, height, 2)?;
        let count = usize::try_from(bytes / 4).map_err(|_| invalid("随机高度容量超过主机地址"))?;
        let mut values = Vec::new();
        values
            .try_reserve_exact(count)
            .map_err(|_| invalid("随机高度分配失败"))?;
        let lower = f64::from(self.min_height);
        let span = f64::from(self.max_height) - lower;
        for z in 0..height {
            if cancel() {
                return Err(invalid("随机高度创建已取消"));
            }
            let normalized_z = f64::from(z) / f64::from(height - 1);
            for x in 0..width {
                let normalized_x = f64::from(x) / f64::from(width - 1);
                let fraction = self.landforms.as_ref().map_or_else(
                    || self.fbm(normalized_x, normalized_z),
                    |landforms| landforms.sample(self, normalized_x, normalized_z),
                );
                let value = (lower + span * fraction) as f32;
                // 浮点末位舍入不应把最终 FLOAT32 样本推出作者指定的区间。
                values.push(value.clamp(self.min_height, self.max_height));
            }
            row_done(z + 1, height);
        }
        if cancel() {
            return Err(invalid("随机高度创建已取消"));
        }
        HeightfieldPayload::from_heights(width, height, values.into(), limits)
    }

    fn fbm(&self, x: f64, z: f64) -> f64 {
        let mut frequency = f64::from(self.frequency);
        let mut amplitude = 1.0;
        let mut sum = 0.0;
        let mut weight = 0.0;
        for octave in 0..self.octaves {
            let seed = self.seed.wrapping_add(octave.wrapping_mul(0x9e37_79b9));
            sum += value_noise(seed, x * frequency, z * frequency) * amplitude;
            weight += amplitude;
            frequency *= 2.0;
            amplitude *= 0.5;
        }
        (sum / weight).clamp(0.0, 1.0)
    }
}

fn value_noise(seed: u32, x: f64, z: f64) -> f64 {
    // 有符号格点用于域扭曲跨越原点；原版本 1 的非负格点位模式保持不变。
    let floor_x = x.floor();
    let floor_z = z.floor();
    let lattice_x = floor_x as i64 as u32;
    let lattice_z = floor_z as i64 as u32;
    let blend_x = smooth(x - floor_x);
    let blend_z = smooth(z - floor_z);
    let lower = lerp(
        lattice_value(seed, lattice_x, lattice_z),
        lattice_value(seed, lattice_x.wrapping_add(1), lattice_z),
        blend_x,
    );
    let upper = lerp(
        lattice_value(seed, lattice_x, lattice_z.wrapping_add(1)),
        lattice_value(seed, lattice_x.wrapping_add(1), lattice_z.wrapping_add(1)),
        blend_x,
    );
    lerp(lower, upper, blend_z)
}

fn lattice_value(seed: u32, x: u32, z: u32) -> f64 {
    // 固定 wrapping 整数哈希跨进程稳定；不依赖标准库随机哈希实现。
    let mut value = seed ^ x.wrapping_mul(0x85eb_ca6b) ^ z.wrapping_mul(0xc2b2_ae35);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    f64::from(value) / f64::from(u32::MAX)
}

fn smooth(t: f64) -> f64 {
    // 五次曲线在格点两侧的一、二阶导数均归零，避免线性格点折痕。
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests;
