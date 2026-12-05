//! 声明动态天空消费的正式纹理及其冷导入角色。
use super::{CanvasSceneEnvironment, EnvironmentMode};
use xor_asset::TextureMipRecipe;
impl CanvasSceneEnvironment {
    pub fn active_cloud_formation_texture(&self) -> Option<&str> {
        self.cloud_formation_texture.as_deref().filter(|_| {
            self.mode != EnvironmentMode::Disabled
                && (self.weather.is_some() || self.atmosphere.is_some())
        })
    }
    /// 预加载、正式打包与GPU派生共同遍历同一稳定的资源集合。
    pub fn active_sky_texture_roles(&self) -> impl Iterator<Item = (&str, TextureMipRecipe)> {
        self.active_moon_textures()
            .into_iter()
            .flat_map(|moon| moon.texture_roles())
            .chain(
                self.active_cloud_formation_texture()
                    .map(|key| (key, TextureMipRecipe::LinearData)),
            )
    }
}
