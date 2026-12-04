//! 月面引用属于稳定场景作者，动画只更新天体方向和月相；不会每帧克隆纹理键。
use super::{CanvasSceneEnvironment, EnvironmentMode};
use xor_asset::{TextureAlphaFilter, TextureMipRecipe};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasMoonTextures {
    /// 月面反照率，按sRGB解码。
    pub color: String,
    /// 视盘空间法线在RGB中编码带符号XYZ，以线性数据保存负Z。月盘覆盖取颜色图Alpha。
    pub phase_normal: String,
}

impl CanvasMoonTextures {
    /// 导入、投影和正式包使用相同的两种角色。
    pub fn texture_roles(&self) -> [(&str, TextureMipRecipe); 2] {
        [
            (
                &self.color,
                TextureMipRecipe::Color {
                    alpha: TextureAlphaFilter::Independent,
                },
            ),
            (&self.phase_normal, TextureMipRecipe::LinearData),
        ]
    }
    pub(super) fn validate_keys(&self) -> Result<(), &'static str> {
        if self.texture_roles().iter().any(|(key, _)| {
            key.trim().is_empty() || key.len() > 2048 || key.chars().any(char::is_control)
        }) {
            return Err("显式月球纹理需要有效的颜色和相位法线引用");
        }
        Ok(())
    }
}

impl CanvasSceneEnvironment {
    /// 仅真实动态天空根生成依赖。关闭时保留作者选择，恢复天气可沿同一路径重新解析。
    pub fn active_moon_textures(&self) -> Option<&CanvasMoonTextures> {
        self.moon_textures.as_deref().filter(|_| {
            self.mode != EnvironmentMode::Disabled
                && (self.atmosphere.is_some() || self.weather.is_some())
        })
    }
}
