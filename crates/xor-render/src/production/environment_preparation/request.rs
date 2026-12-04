//! 请求只携带有界CPU描述符，不在request阶段访问文件或持有GPU句柄。
use super::{config::MAX_STRING_BYTES, error::EnvironmentPreparationError};
use crate::production::EnvironmentAssetKey;
use std::{mem::size_of, path::PathBuf};
use xor_asset::{EnvironmentImportContext, EnvironmentImportSettings};

#[derive(Debug, Clone)]
pub struct EnvironmentPrepareRequest {
    pub asset_key: EnvironmentAssetKey,
    pub revision: u64,
    pub path: PathBuf,
    pub settings: EnvironmentImportSettings,
    pub context: EnvironmentImportContext,
}

impl EnvironmentPrepareRequest {
    /// 路径仅存入描述符；真实打开/有限头预检均由worker执行。
    pub fn new(asset_key: EnvironmentAssetKey, revision: u64, path: PathBuf) -> Self {
        Self {
            asset_key,
            revision,
            path,
            settings: Default::default(),
            context: Default::default(),
        }
    }

    pub(super) fn control_bytes(&self) -> Result<u64, EnvironmentPreparationError> {
        self.asset_key
            .validate()
            .map_err(EnvironmentPreparationError::Asset)?;
        for value in [&self.asset_key.namespace, &self.asset_key.key] {
            if value.len() > MAX_STRING_BYTES || value.capacity() > MAX_STRING_BYTES {
                return Err(EnvironmentPreparationError::InvalidRequest(
                    "HDR namespace/key长度及拥有容量不得超过4096B",
                ));
            }
        }
        let path = self
            .path
            .to_str()
            .ok_or(EnvironmentPreparationError::InvalidRequest(
                "HDR路径必须是有效Unicode",
            ))?;
        if path.is_empty()
            || path.len() > MAX_STRING_BYTES
            || self.path.capacity() > MAX_STRING_BYTES
        {
            return Err(EnvironmentPreparationError::InvalidRequest(
                "HDR路径长度及拥有容量必须在1..=4096B内",
            ));
        }
        self.context
            .header_allowance_bytes()
            .map_err(EnvironmentPreparationError::Import)?;
        // 同一个Arc token同时拥有描述符与状态；外部handle不复制这些字符串。
        let bytes = size_of::<super::handle::RequestState>()
            .checked_add(2 * size_of::<usize>())
            .and_then(|n| n.checked_add(self.asset_key.namespace.capacity()))
            .and_then(|n| n.checked_add(self.asset_key.key.capacity()))
            .and_then(|n| n.checked_add(self.path.capacity()))
            .ok_or(EnvironmentPreparationError::CapacityOverflow)?;
        u64::try_from(bytes).map_err(|_| EnvironmentPreparationError::CapacityOverflow)
    }
}
