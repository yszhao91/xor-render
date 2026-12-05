//! 该值不承载像素与对象集合；混合日志先统一validate，之后可无失败提交规范值。
use super::{rotation, CanvasEnvironmentError};
use crate::production::EnvironmentAssetKey;
#[repr(u32)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnvironmentMode {
    #[default]
    Preview = 0,
    Disabled = 1,
    HdrIbl = 2,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CanvasSceneEnvironment {
    /// 可重放的场景天气作者与当前着色快照，静态旧场景省略两者。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<std::sync::Arc<super::CanvasWeather>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atmosphere: Option<super::CanvasAtmosphere>,
    /// 可选的月面颜色和月相法线，使用项目纹理目录的稳定身份。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moon_textures: Option<std::sync::Arc<super::CanvasMoonTextures>>,
    /// 线性RGBA8的32³云形。稳定键指向按Z顺序8列4行的256×128无损图册。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud_formation_texture: Option<std::sync::Arc<str>>,
    /// 同一份世界遮蔽作者用于雨雪、表面沉积与听者曝光查询。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_shelter: Option<std::sync::Arc<super::CanvasWeatherShelter>>,
    pub mode: EnvironmentMode,
    pub asset_key: Option<EnvironmentAssetKey>,
    /// 同原材质稳定键；None关闭，实际域资格由冷prepare统一核对。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_process_material: Option<String>,
    pub rotation_xyzw: [f32; 4],
    pub intensity: f32,
    /// None严格保持旧图；解析雾独立于天空/IBL模式。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fog: Option<super::CanvasHeightFog>,
}
impl Default for CanvasSceneEnvironment {
    fn default() -> Self {
        Self {
            mode: EnvironmentMode::Preview,
            asset_key: None,
            post_process_material: None,
            rotation_xyzw: [0.0, 0.0, 0.0, 1.0],
            intensity: 1.0,
            fog: None,
            weather: None,
            atmosphere: None,
            moon_textures: None,
            cloud_formation_texture: None,
            weather_shelter: None,
        }
    }
}
impl CanvasSceneEnvironment {
    /// 世界向量到环境空间的逆旋转；验证与validate使用同一规范化合同。
    pub fn world_to_environment_rows(&self) -> Result<[[f32; 4]; 3], CanvasEnvironmentError> {
        Ok(rotation::inverse_rows(self.validate()?.rotation_xyzw))
    }
    /// 返回规范化clone，不触碰任何实例/日志游标；调用方须先validate所有联合变更。
    pub fn validate(&self) -> Result<Self, CanvasEnvironmentError> {
        if !self.intensity.is_finite() || !(0.0..=65504.0).contains(&self.intensity) {
            return Err(CanvasEnvironmentError::InvalidIntensity);
        }
        if self.mode == EnvironmentMode::HdrIbl && self.asset_key.is_none() {
            return Err(CanvasEnvironmentError::MissingHdrAsset);
        }
        if self
            .asset_key
            .as_ref()
            .is_some_and(|key| key.validate().is_err())
        {
            return Err(CanvasEnvironmentError::InvalidAssetKey);
        }
        if self.post_process_material.as_ref().is_some_and(|key| {
            key.trim().is_empty() || key.len() > 2048 || key.chars().any(char::is_control)
        }) {
            return Err(CanvasEnvironmentError::InvalidAssetKey);
        }
        if self.cloud_formation_texture.as_deref().is_some_and(|key| {
            key.trim().is_empty() || key.len() > 2048 || key.chars().any(char::is_control)
        }) {
            return Err(CanvasEnvironmentError::InvalidAssetKey);
        }
        if let Some(moon) = &self.moon_textures {
            moon.validate_keys()
                .map_err(CanvasEnvironmentError::InvalidWeather)?;
        }
        if let Some(fog) = &self.fog {
            fog.validate().map_err(CanvasEnvironmentError::InvalidFog)?;
            if !(fog.base_height_m as f32).is_finite() {
                return Err(CanvasEnvironmentError::InvalidFog(super::CanvasFogError(
                    "局部雾基高无法表示",
                )));
            }
        }
        if let Some(sky) = &self.atmosphere {
            sky.validate()
                .map_err(CanvasEnvironmentError::InvalidWeather)?;
            if !(sky.cloud_base_height_m as f32).is_finite() {
                return Err(CanvasEnvironmentError::InvalidWeather(
                    "局部云底基高无法表示",
                ));
            }
        }
        if let Some(weather) = &self.weather {
            weather
                .validate()
                .map_err(CanvasEnvironmentError::InvalidWeather)?;
        }
        let rotation_xyzw = rotation::normalized(self.rotation_xyzw)?;
        Ok(Self {
            rotation_xyzw,
            ..self.clone()
        })
    }
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasSceneEnvironmentUpdate {
    pub environment: CanvasSceneEnvironment,
}
