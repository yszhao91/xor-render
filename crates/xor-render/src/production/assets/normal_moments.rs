//! 法线统计与作者纹理修订的冷配对目录；不形成第二像素资产权威。
use super::RenderTextureAsset;
use std::sync::Arc;
use xor_base::{XorError, XorResult};

/// 两张统计面属于同一作者版本；热分类只检查描述和整个chain的共享身份。
#[derive(Debug, Clone)]
pub struct RenderNormalMomentAsset {
    pub texture_key: String,
    pub texture_revision: u64,
    pub chain: Arc<xor_asset::NormalMomentChain>,
}
impl PartialEq for RenderNormalMomentAsset {
    fn eq(&self, other: &Self) -> bool {
        self.texture_key == other.texture_key
            && self.texture_revision == other.texture_revision
            && Arc::ptr_eq(&self.chain, &other.chain)
    }
}
impl RenderNormalMomentAsset {
    /// 只在导入/发布/冷包准入验证；实际作者mip摘要与统计两面必须配对。
    pub fn validate_against_author(&self, texture: &RenderTextureAsset) -> XorResult<()> {
        if self.texture_key != texture.key || self.texture_revision != texture.revision {
            return Err(XorError::message("法线统计与作者纹理key/revision不匹配"));
        }
        texture
            .validate_author()
            .map_err(|error| XorError::message(error.to_string()))?;
        self.chain.validate_against_author(
            texture.srgb,
            texture.mip_provenance,
            texture
                .mips
                .iter()
                .map(|m| (m.width, m.height, m.rgba8.as_ref())),
        )
    }
    /// 映射原Typed载荷只共享统计owner；缺统计保持None，不从旧归一mip猜测方差。
    pub fn from_payload(
        texture: &RenderTextureAsset,
        payload: &xor_asset::TexturePayload,
    ) -> XorResult<Option<Self>> {
        let Some(chain) = &payload.normal_statistics else {
            return Ok(None);
        };
        let pair = Self {
            texture_key: texture.key.clone(),
            texture_revision: texture.revision,
            chain: chain.clone(),
        };
        pair.validate_against_author(texture)?;
        Ok(Some(pair))
    }
}
