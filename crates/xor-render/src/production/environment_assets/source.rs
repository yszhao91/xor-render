//! 规范RGBA32F与已打包RGBA16F共同由Arc持有；无公开可变像素或反序列化绕过验证。
use super::{preparation, EnvironmentAssetError, EnvironmentAssetKey, EnvironmentQuantization};
use crate::production::environment_preparation::memory::{HostLease, HostMemoryError};
use std::sync::Arc;
use xor_asset::{EnvironmentMetadata, EnvironmentPayload};
#[derive(Debug, Clone)]
pub struct RenderEnvironmentAsset {
    asset_key: Arc<EnvironmentAssetKey>,
    revision: u64,
    // 一个不可变来源同时持有原payload与一次half派生；alias不重新构造。
    source: Arc<preparation::PreparedPayload>,
    // 同步旧入口为unmanaged；受管clone共享真实像素owner的同一次HOST凭证。
    host_lease: Option<HostLease>,
}
impl RenderEnvironmentAsset {
    /// 消费已验证不可变载荷；保留预算、原float位模式hash和一次性half派生。
    pub fn from_payload(
        namespace: impl Into<String>,
        key: impl Into<String>,
        revision: u64,
        payload: EnvironmentPayload,
    ) -> Result<Self, EnvironmentAssetError> {
        let asset_key = EnvironmentAssetKey {
            namespace: namespace.into(),
            key: key.into(),
        };
        asset_key.validate()?;
        let prepared = preparation::prepare(payload)?;
        Ok(Self::from_prepared(asset_key, revision, prepared))
    }
    fn from_prepared(
        asset_key: EnvironmentAssetKey,
        revision: u64,
        prepared: preparation::PreparedPayload,
    ) -> Self {
        Self {
            asset_key: Arc::new(asset_key),
            revision,
            source: Arc::new(prepared),
            host_lease: None,
        }
    }
    /// 只供CPU合同/消融；共享实际准备和完整装配，生产构造不包含时钟。
    #[cfg(test)]
    pub(super) fn prepare_for_test(
        namespace: &str,
        key: &str,
        revision: u64,
        payload: EnvironmentPayload,
        variant: super::test_support::CpuPreparationVariant,
    ) -> Result<(Self, super::test_support::CpuPreparationTimings), EnvironmentAssetError> {
        let started = web_time::Instant::now();
        let asset_key = EnvironmentAssetKey {
            namespace: namespace.into(),
            key: key.into(),
        };
        asset_key.validate()?;
        let (prepared, mut timings) = preparation::prepare_profiled(payload, variant)?;
        let asset = Self::from_prepared(asset_key, revision, prepared);
        timings.total_cpu_us = started.elapsed().as_secs_f64() * 1e6;
        Ok((asset, timings))
    }
    pub fn asset_key(&self) -> &EnvironmentAssetKey {
        &self.asset_key
    }
    pub fn namespace(&self) -> &str {
        &self.asset_key.namespace
    }
    pub fn key(&self) -> &str {
        &self.asset_key.key
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn content_id(&self) -> [u8; 32] {
        self.source.content_id
    }
    pub fn width(&self) -> u32 {
        self.source.payload.width()
    }
    pub fn height(&self) -> u32 {
        self.source.payload.height()
    }
    pub fn rgba32f(&self) -> &[[f32; 4]] {
        self.source.payload.rgba32f()
    }
    pub fn rgba16f_le(&self) -> &[u8] {
        &self.source.rgba16f_le
    }
    pub fn metadata(&self) -> &EnvironmentMetadata {
        self.source.payload.metadata()
    }
    /// 冷持有计量的同prepared身份/结构字节；像素与metadata动态数组由调用者分别按owner去重。
    pub fn retained_source_overhead(&self) -> (usize, u64) {
        (
            Arc::as_ptr(&self.source) as usize,
            std::mem::size_of::<preparation::PreparedPayload>() as u64,
        )
    }
    pub fn quantization(&self) -> &EnvironmentQuantization {
        &self.source.quantization
    }
    /// 原已验证payload的借用；冷codec不会复制像素或从half反推原源。
    pub(in crate::production) fn payload(&self) -> &EnvironmentPayload {
        &self.source.payload
    }
    /// 重新附业务身份并共享完整来源；不重扫像素、重新量化或丢弃原HOST凭证。
    pub(in crate::production) fn with_identity(
        &self,
        namespace: impl Into<String>,
        key: impl Into<String>,
        revision: u64,
    ) -> Result<Self, EnvironmentAssetError> {
        let asset_key = EnvironmentAssetKey {
            namespace: namespace.into(),
            key: key.into(),
        };
        asset_key.validate()?;
        // 新String/身份没有原HOST票据；同身份直接clone才能保持费用与最后owner相符。
        if self.host_lease.is_some() {
            if asset_key != *self.asset_key || revision != self.revision {
                return Err(EnvironmentAssetError::ManagedIdentityChange);
            }
            return Ok(self.clone());
        }
        Ok(Self {
            asset_key: Arc::new(asset_key),
            revision,
            source: Arc::clone(&self.source),
            host_lease: self.host_lease.clone(),
        })
    }
    /// 派生缓存只允许同真实不可变来源共享，独立相同像素不合并owner。
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn shares_source_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.source, &other.source)
    }
    /// 只用于冷包owner等价类；不按内容合并，也不会序列化地址。
    pub(in crate::production) fn source_owner_identity(&self) -> usize {
        Arc::as_ptr(&self.source) as usize
    }
    /// HOST固定包络计实际prepared堆内结构；Arc控制块由HOST账本另计。
    pub(in crate::production) fn prepared_source_bytes() -> usize {
        std::mem::size_of::<preparation::PreparedPayload>()
    }
    pub(in crate::production) fn attach_host_lease(
        &mut self,
        lease: HostLease,
    ) -> Result<(), HostMemoryError> {
        if self.host_lease.is_some() {
            return Err(HostMemoryError::AlreadyManaged);
        }
        self.host_lease = Some(lease);
        Ok(())
    }
    pub(in crate::production) fn host_is_managed(&self) -> bool {
        self.host_lease.is_some()
    }
    pub(in crate::production) fn host_capacity_bytes(&self) -> Option<u64> {
        self.host_lease.as_ref().map(HostLease::bytes)
    }
    pub(in crate::production) fn host_is_sole_owner(&self) -> bool {
        self.host_lease
            .as_ref()
            .is_some_and(HostLease::is_sole_owner)
    }
}
impl PartialEq for RenderEnvironmentAsset {
    fn eq(&self, other: &Self) -> bool {
        self.asset_key == other.asset_key
            && self.revision == other.revision
            && self.content_id() == other.content_id()
    }
}
impl Eq for RenderEnvironmentAsset {}
