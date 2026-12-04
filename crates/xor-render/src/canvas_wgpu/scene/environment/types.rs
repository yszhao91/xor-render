//! CPU源身份与不重复创建的派生版本键；不重hash像素。
use crate::production::{EnvironmentAssetKey, RenderEnvironmentAsset};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EnvironmentSourceIdentity {
    pub key: EnvironmentAssetKey,
    pub revision: u64,
    pub content_id: [u8; 32],
}

impl EnvironmentSourceIdentity {
    /// 已验证不可变资产的标量身份比较，稳定帧无需克隆两个业务字符串。
    pub(super) fn matches(&self, asset: &RenderEnvironmentAsset) -> bool {
        &self.key == asset.asset_key()
            && self.revision == asset.revision()
            && self.content_id == asset.content_id()
    }
    pub(super) fn collides(&self, asset: &RenderEnvironmentAsset) -> bool {
        &self.key == asset.asset_key()
            && self.revision == asset.revision()
            && self.content_id != asset.content_id()
    }
    pub(super) fn new(asset: &RenderEnvironmentAsset) -> Self {
        Self {
            key: asset.asset_key().clone(),
            revision: asset.revision(),
            content_id: asset.content_id(),
        }
    }
}
