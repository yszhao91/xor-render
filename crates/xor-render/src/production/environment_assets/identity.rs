//! 内容digest独立于业务key/revision；源更新冷路径验证碰撞，稳定帧只比较已验证身份。
use super::{EnvironmentAssetError, RenderEnvironmentAsset};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentAssetKey {
    pub namespace: String,
    pub key: String,
}
impl EnvironmentAssetKey {
    pub fn validate(&self) -> Result<(), EnvironmentAssetError> {
        if self.namespace.trim().is_empty() || self.key.trim().is_empty() {
            Err(EnvironmentAssetError::InvalidKey)
        } else {
            Ok(())
        }
    }
}
pub(super) fn content_id(width: u32, height: u32, rgba: &[[f32; 4]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    // 版本/色彩/单位前缀属于规范内容，EXPOSURE并未再次校正因此不改像素hash。
    hash.update(b"XOR_ENV_RGBA32F_LINEAR_REC709_D65_ENCODED_RADIANCE_V1\0");
    hash.update(width.to_le_bytes());
    hash.update(height.to_le_bytes());
    // 小端设备直接消费已验证连续Pod载荷；不产生整图中间Vec，hash仍覆盖全部原f32位模式。
    #[cfg(target_endian = "little")]
    hash.update(bytemuck::cast_slice::<[f32; 4], u8>(rgba));
    #[cfg(target_endian = "big")]
    for pixel in rgba {
        for component in pixel {
            hash.update(component.to_bits().to_le_bytes());
        }
    }
    hash.finalize().into()
}
/// 同时检查当前目录与候选目录，包含快照内部重复；没有对像素再次hash/pack。
pub fn validate_environment_identities(
    previous: &[RenderEnvironmentAsset],
    next: &[RenderEnvironmentAsset],
) -> Result<(), EnvironmentAssetError> {
    let mut seen = HashMap::new();
    for asset in previous.iter().chain(next) {
        asset.asset_key().validate()?;
        if let Some(content) =
            seen.insert((asset.asset_key(), asset.revision()), asset.content_id())
        {
            if content != asset.content_id() {
                return Err(EnvironmentAssetError::IdentityCollision {
                    asset_key: asset.asset_key().clone(),
                    revision: asset.revision(),
                });
            }
        }
    }
    Ok(())
}
