//! 原Worker验证的不可变控制源；不存域/TRS，不重算高程，不复制RGBA。
use std::sync::Arc;
use xor_asset::TerrainControlPayload;
use xor_base::{XorError, XorResult};

/// 与普通颜色贴图分开的线性RGBA8控制目录，来源证明由原资源工作流持有。
#[derive(Debug, Clone)]
pub struct RenderTerrainControlAsset {
    key: String,
    revision: u64,
    source: Arc<TerrainControlPayload>,
}
impl RenderTerrainControlAsset {
    /// 借同typedReady Arc；内容/规范摘要已由不可变payload构造器完整验证。
    pub fn from_payload(
        key: String,
        revision: u64,
        source: Arc<TerrainControlPayload>,
    ) -> XorResult<Self> {
        if key.trim().is_empty() || revision == 0 {
            return Err(XorError::message("地表控制渲染来源key/revision无效"));
        }
        Ok(Self {
            key,
            revision,
            source,
        })
    }
    pub fn key(&self) -> &str {
        &self.key
    }
    /// 当前真实作者key堆容量；仅冷联合预算借用，不编码、不改变来源身份。
    pub fn key_capacity_bytes(&self) -> u64 {
        self.key.capacity() as u64
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn source(&self) -> &Arc<TerrainControlPayload> {
        &self.source
    }
}
impl PartialEq for RenderTerrainControlAsset {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.revision == other.revision
            && Arc::ptr_eq(&self.source, &other.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terrain_control_render_source_borrows_ready_payload_without_height_or_pixel_copy() {
        let source = Arc::new(TerrainControlPayload::automatic(3, 5, Default::default()).unwrap());
        let asset = RenderTerrainControlAsset::from_payload(
            "asset:0000000000000001".into(),
            1,
            source.clone(),
        )
        .unwrap();
        assert!(Arc::ptr_eq(asset.source(), &source));
        assert_eq!(asset.source().rgba().as_ptr(), source.rgba().as_ptr());
        assert_eq!(asset, asset.clone());
        assert!(RenderTerrainControlAsset::from_payload(" ".into(), 1, source.clone()).is_err());
        assert!(RenderTerrainControlAsset::from_payload("key".into(), 0, source).is_err());
    }
}
