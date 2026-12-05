//! 原环境输入验证与包目录验证后，只核对真实HDR引用；关闭模式不制造假依赖。
use super::{invalid, RenderSceneAssetsError};
use crate::{
    canvas_scene::{CanvasSceneSnapshot, EnvironmentMode},
    production::RenderAssetSnapshot,
};

pub(super) fn validate_reference(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> Result<(), RenderSceneAssetsError> {
    if let Some(key) = scene.environment.active_cloud_formation_texture() {
        assets
            .cloud_formation_mip(key)
            .map_err(|reason| invalid("云形体纹理", key, reason))?;
    }
    if let Some(moon) = scene.environment.active_moon_textures() {
        moon.validate_sources(assets)
            .map_err(|(key, reason)| invalid("月球纹理", key, reason))?;
    }
    if let Some(key) = &scene.environment.post_process_material {
        assets
            .post_process_material(key)
            .map_err(|reason| invalid("ScenePost引用", key, reason))?;
    }
    if scene.environment.mode != EnvironmentMode::HdrIbl {
        return Ok(());
    }
    let key = scene
        .environment
        .asset_key
        .as_ref()
        .ok_or_else(|| invalid("环境引用", "", "实际HDR环境必须具有明确资产引用"))?;
    if assets
        .environments
        .iter()
        .any(|asset| asset.asset_key() == key)
    {
        Ok(())
    } else {
        Err(invalid(
            "环境引用",
            &key.key,
            format!("HDR资产不存在，命名空间：{}", key.namespace),
        ))
    }
}

impl crate::canvas_scene::CanvasMoonTextures {
    /// 正式包和实际GPU预检在选择变更时共同核对物理颜色空间、角色及来源。
    pub(crate) fn validate_sources<'a>(
        &'a self,
        assets: &RenderAssetSnapshot,
    ) -> Result<(), (&'a str, &'static str)> {
        for (key, recipe) in self.texture_roles() {
            let texture = assets
                .texture(key)
                .ok_or((key, "显式月球纹理未在资产目录中找到"))?;
            if texture.mip_provenance.is_none_or(|p| p.recipe() != recipe)
                || texture.srgb != matches!(recipe, xor_asset::TextureMipRecipe::Color { .. })
            {
                return Err((key, "月面颜色须为sRGB独立色，月相法线须为线性XYZ/A数据"));
            }
        }
        Ok(())
    }
}

impl RenderAssetSnapshot {
    /// 此紧凑图册只在源mip0表示完整体素。普通二维派生mip会跨切片，不能拿来构造32³数据。
    pub(crate) fn cloud_formation_mip(
        &self,
        key: &str,
    ) -> Result<&crate::production::RenderTextureMip, &'static str> {
        let texture = self.texture(key).ok_or("找不到声明的云形纹理")?;
        if texture.srgb
            || texture
                .mip_provenance
                .is_none_or(|p| p.recipe() != xor_asset::TextureMipRecipe::LinearData)
        {
            return Err("云形体纹理须保留线性RGBA8");
        }
        texture
            .mips
            .first()
            .filter(|m| {
                m.width == 256
                    && m.height == 128
                    && m.rgba8.len() as u64 == crate::production::CLOUD_FORMATION_BYTES
            })
            .ok_or("云形体纹理须由32张32×32切片按8列4行紧密排列")
    }
}
