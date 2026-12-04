//! 高光抗锯齿的唯一作者配置；不改变材质roughness或法线纹理数据。
/// Scene/Game的高光过滤选择；CAD始终保留原采样与作者细节。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpecularAaMode {
    /// 没有几何高光过滤；关闭时仍保留并验证作者预设。
    #[default]
    Disabled,
    /// 基于屏幕空间几何法线变化有界增加有效roughness。
    Geometric,
    /// 几何过滤加显式原源法线统计；缺统计保持几何路径。
    GeometricAndTexture,
    /// 固定有界的实际法线子足迹；不要求统计侧载，超域保留几何过滤。
    TextureFootprint,
}
impl SpecularAaMode {
    /// GUI、CLI与项目设置的规范标签，不接受别名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::Geometric => "Geometric",
            Self::GeometricAndTexture => "GeometricAndTexture",
            Self::TextureFootprint => "TextureFootprint",
        }
    }
}
impl std::str::FromStr for SpecularAaMode {
    type Err = SpecularAaSettingsError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Disabled" => Ok(Self::Disabled),
            "Geometric" => Ok(Self::Geometric),
            "GeometricAndTexture" => Ok(Self::GeometricAndTexture),
            "TextureFootprint" => Ok(Self::TextureFootprint),
            _ => Err(SpecularAaSettingsError {
                field: "specular_aa",
                reason: "模式只能为Disabled、Geometric、GeometricAndTexture或TextureFootprint",
            }),
        }
    }
}

/// 几何法线过滤预设；默认是内部有界算法预设，未宣称设备成本最优。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpecularAaSettings {
    /// 屏幕空间导数贡献比例，合法范围[0,.25]。
    pub screen_space_variance: f32,
    /// 限制NDF带宽增量的幅度，合法范围`[0,1]`。
    pub threshold: f32,
}
impl Default for SpecularAaSettings {
    fn default() -> Self {
        Self {
            screen_space_variance: 0.15,
            threshold: 0.2,
        }
    }
}

/// 作者预设错误；休眠数值也必须在GPU资源创建前拒绝。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecularAaSettingsError {
    pub field: &'static str,
    pub reason: &'static str,
}
impl std::fmt::Display for SpecularAaSettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "几何高光抗锯齿参数 {} 无效：{}", self.field, self.reason)
    }
}
impl std::error::Error for SpecularAaSettingsError {}

impl SpecularAaSettings {
    /// 保留完整f32位；wire和设置投影使用同一字段顺序。
    pub const fn values(self) -> [f32; 2] {
        [self.screen_space_variance, self.threshold]
    }
    /// GUI原f64先验证，再转换并验证实际上传f32；不会将越界值舍入成合法端点。
    pub fn from_f64(values: [f64; 2]) -> Result<Self, SpecularAaSettingsError> {
        validate_values(values)?;
        let result = Self {
            screen_space_variance: values[0] as f32,
            threshold: values[1] as f32,
        };
        result.validate()?;
        Ok(result)
    }
    /// 不依赖启用模式，禁止通过关闭过滤隐藏非法作者预设。
    pub fn validate(self) -> Result<(), SpecularAaSettingsError> {
        validate_values(self.values().map(f64::from))
    }
}
fn validate_values(values: [f64; 2]) -> Result<(), SpecularAaSettingsError> {
    for (field, value, maximum) in [
        (
            "specular_aa_settings.screen_space_variance",
            values[0],
            0.25,
        ),
        ("specular_aa_settings.threshold", values[1], 1.0),
    ] {
        if !value.is_finite() || !(0.0..=maximum).contains(&value) {
            return Err(SpecularAaSettingsError {
                field,
                reason: "数值必须有限且在生产允许范围内",
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
