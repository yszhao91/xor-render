//! 环境内容碰撞不能被版本号或外部hash掩盖；纯计划可保留旧有效GPU状态。
use super::EnvironmentAssetKey;
use std::{error::Error, fmt};
#[derive(Debug, Clone, PartialEq)]
pub enum EnvironmentAssetError {
    InvalidKey,
    /// 受管来源只能clone原身份；新身份必须独立受控准入。
    ManagedIdentityChange,
    Payload(xor_asset::EnvironmentImportError),
    CapacityOverflow,
    IdentityCollision {
        asset_key: EnvironmentAssetKey,
        revision: u64,
    },
}
impl EnvironmentAssetError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::ManagedIdentityChange => "受管HDR来源不能以旧HOST凭证更换身份",
            Self::InvalidKey => "环境namespace/key必须非空",
            Self::Payload(e) => e.reason(),
            Self::CapacityOverflow => "环境资产字节算术溢出",
            Self::IdentityCollision { .. } => "同环境namespace/key/revision对应不同规范内容",
        }
    }
}
impl fmt::Display for EnvironmentAssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentityCollision {
                asset_key,
                revision,
            } => write!(
                f,
                "{}：{}/{} revision={revision}",
                self.reason(),
                asset_key.namespace,
                asset_key.key
            ),
            Self::Payload(error) => fmt::Display::fmt(error, f),
            _ => f.write_str(self.reason()),
        }
    }
}
impl Error for EnvironmentAssetError {}
