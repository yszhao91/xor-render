//! 解析高度雾作者输入；参数只存数据/校验，不持有GPU或另一份环境状态。
use std::fmt;
#[cfg(test)]
mod tests;

/// 全球常色解析介质；米制密度/高度与线性HDR颜色，非体积雾或物理大气。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasHeightFog {
    pub color_linear: [f32; 3],
    /// 在base高度以下，沿此距离的透过率为e^-1。
    pub attenuation_distance_m: f32,
    /// 作者世界绝对Y；大坐标入口在f64中减原WorldFrame的originY。
    pub base_height_m: f64,
    /// 米的倒数；0为均匀距离雾，上方每升高1/k米密度乘e^-1。
    pub height_falloff_per_m: f32,
    pub start_distance_m: f32,
    /// 只封顶积分长度，不让更远表面突然失去雾。
    pub max_distance_m: f32,
    pub max_opacity: f32,
}
impl Default for CanvasHeightFog {
    fn default() -> Self {
        Self {
            color_linear: [0.5, 0.6, 0.7],
            attenuation_distance_m: 2000.,
            base_height_m: 0.,
            height_falloff_per_m: 0.01,
            start_distance_m: 0.,
            max_distance_m: 100_000.,
            max_opacity: 1.,
        }
    }
}
/// 无法准入的作者输入不能静默夹值或关闭效果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasFogError(pub &'static str);
impl fmt::Display for CanvasFogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "解析高度雾: {}", self.0)
    }
}
impl std::error::Error for CanvasFogError {}
impl CanvasHeightFog {
    /// 原世界米制与线性HDR参数准入；无自动夹值，关闭也不吞非法参数。
    pub fn validate(&self) -> Result<(), CanvasFogError> {
        if self
            .color_linear
            .iter()
            .any(|v| !v.is_finite() || !(0. ..=65504.).contains(v))
        {
            return Err(CanvasFogError(
                "颜色要求有限非负线性HDR，逐通道不得超过65504",
            ));
        }
        if !self.attenuation_distance_m.is_finite()
            || !(0.01..=1_000_000.).contains(&self.attenuation_distance_m)
            || !self.height_falloff_per_m.is_finite()
            || !(0. ..=1000.).contains(&self.height_falloff_per_m)
            || !self.base_height_m.is_finite()
        {
            return Err(CanvasFogError("衰减距离、世界基高或高度衰减系数无效"));
        }
        if !self.start_distance_m.is_finite()
            || self.start_distance_m < 0.
            || !self.max_distance_m.is_finite()
            || !(0.01..=1_000_000.).contains(&self.max_distance_m)
            || self.start_distance_m >= self.max_distance_m
            || !self.max_opacity.is_finite()
            || !(0. ..=1.).contains(&self.max_opacity)
        {
            return Err(CanvasFogError("起始/最大米制距离须有序，不透明度须在0..1"));
        }
        Ok(())
    }
    /// 返回局部派生值，不修改作者或创造另一原点；最后f32打包仍须获准可表示域。
    pub(crate) fn localized(&self, origin_y: f64) -> Result<Self, CanvasFogError> {
        self.validate()?;
        if !origin_y.is_finite() {
            return Err(CanvasFogError("雾基高的世界原点无效"));
        }
        let mut result = self.clone();
        result.base_height_m -= origin_y;
        if !result.base_height_m.is_finite() || (result.base_height_m as f32).is_infinite() {
            return Err(CanvasFogError("局部基高无法表示，不能在Shader做大坐标差分"));
        }
        Ok(result)
    }
}
