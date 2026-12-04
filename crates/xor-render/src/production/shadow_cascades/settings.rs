//! 原f64域先校验，窄化后的f32再校验；不靠夹值修改作者预设。
/// 方向级联投影/过渡与每级texel偏移；Single休眠值同样保存和验证。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowCascadeSettings {
    /// 世界距离，实际view还需大于near且不超过其far。
    pub max_distance: f32,
    /// 透视对数/均匀混合比例；正交保持线性。
    pub split_lambda: f32,
    /// 前一分段长度的双级过渡比例。
    pub blend_fraction: f32,
    /// 最后一段向全亮渐变的比例。
    pub fade_fraction: f32,
    /// 每级world texel的法线偏移量。
    pub normal_bias_texels: f32,
    /// 每级world texel与depth span换算的receiver偏移量。
    pub receiver_bias_texels: f32,
}
/// 严格作者配置失败；产品与运行包保持同字段/说明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowCascadeSettingsError {
    pub field: &'static str,
    pub reason: &'static str,
}
impl std::fmt::Display for ShadowCascadeSettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "级联阴影参数 {} 无效：{}", self.field, self.reason)
    }
}
impl std::error::Error for ShadowCascadeSettingsError {}
impl Default for ShadowCascadeSettings {
    fn default() -> Self {
        Self {
            max_distance: 100.0,
            split_lambda: 0.5,
            blend_fraction: 0.1,
            fade_fraction: 0.1,
            normal_bias_texels: 1.0,
            receiver_bias_texels: 1.0,
        }
    }
}
impl ShadowCascadeSettings {
    /// 固定六字段顺序，供codec比较原bits或产品构造使用。
    pub fn values(self) -> [f32; 6] {
        [
            self.max_distance,
            self.split_lambda,
            self.blend_fraction,
            self.fade_fraction,
            self.normal_bias_texels,
            self.receiver_bias_texels,
        ]
    }
    /// 任意运行模式均严格校验，不因当前未启用而吞非法作者数据。
    pub fn validate(&self) -> Result<(), ShadowCascadeSettingsError> {
        validate_values(self.values().map(f64::from))
    }
    /// 保存原Number前先校验原f64值，拒绝舍入绕过边界或正距离下溢为零。
    pub fn from_f64(values: [f64; 6]) -> Result<Self, ShadowCascadeSettingsError> {
        validate_values(values)?;
        let [max_distance, split_lambda, blend_fraction, fade_fraction, normal_bias_texels, receiver_bias_texels] =
            values.map(|v| v as f32);
        let result = Self {
            max_distance,
            split_lambda,
            blend_fraction,
            fade_fraction,
            normal_bias_texels,
            receiver_bias_texels,
        };
        result.validate()?;
        Ok(result)
    }
}
fn validate_values(values: [f64; 6]) -> Result<(), ShadowCascadeSettingsError> {
    let fields = [
        "max_distance",
        "split_lambda",
        "blend_fraction",
        "fade_fraction",
        "normal_bias_texels",
        "receiver_bias_texels",
    ];
    for (index, value) in values.into_iter().enumerate() {
        let reason = if !value.is_finite() {
            Some("必须为有限数")
        } else if index == 0 {
            (value <= 0.0).then_some("世界最大距离必须大于零")
        } else {
            let upper = [0.0, 1.0, 0.5, 1.0, 8.0, 8.0][index];
            (!(0.0..=upper).contains(&value)).then_some(match index {
                1 => "分割混合必须在0到1之间",
                2 => "过渡比例必须在0到0.5之间",
                3 => "远端渐变必须在0到1之间",
                _ => "texel偏移必须在0到8之间",
            })
        };
        if let Some(reason) = reason {
            return Err(ShadowCascadeSettingsError {
                field: fields[index],
                reason,
            });
        }
    }
    Ok(())
}
