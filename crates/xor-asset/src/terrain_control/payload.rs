//! RGBA8是线性作者控制数据；RGB预乘，A覆盖，零texel保留自动规则。
use super::{limits::invalid, TerrainControlLimits};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use xor_base::XorResult;
pub const TERRAIN_CONTROL_VERSION: u32 = 1;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainControlPayload {
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
    digest: [u8; 32],
}
impl TerrainControlPayload {
    /// 只借已分配Arc；整个源必须满足逐texel R+G+B=A，不修补非法作者数据。
    pub fn from_rgba(
        width: u32,
        height: u32,
        rgba: Arc<[u8]>,
        limits: TerrainControlLimits,
    ) -> XorResult<Self> {
        let bytes = limits.checked(width, height, 1, 0)?;
        if rgba.len() != bytes {
            return Err(invalid("RGBA长度与矩形尺寸不一致"));
        }
        validate_rgba(&rgba)?;
        let digest = digest(width, height, &rgba);
        Ok(Self {
            width,
            height,
            rgba,
            digest,
        })
    }
    /// 完全自动地表，受限分配一次；不是每帧创建的另一份控制图。
    pub fn automatic(width: u32, height: u32, limits: TerrainControlLimits) -> XorResult<Self> {
        let bytes = limits.checked(width, height, 2, 0)?;
        let mut values = Vec::new();
        values
            .try_reserve_exact(bytes)
            .map_err(|_| invalid("控制源分配失败"))?;
        values.resize(bytes, 0);
        Self::from_rgba(width, height, values.into(), limits)
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    /// 冷适配器借用同一来源；调用者仍须把持有的旧源加入自己的联合容量账。
    pub fn rgba_arc(&self) -> Arc<[u8]> {
        Arc::clone(&self.rgba)
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn logical_bytes(&self) -> u64 {
        self.rgba.len() as u64
    }
}
pub(super) fn validate_rgba(raw: &[u8]) -> XorResult<()> {
    for texel in raw.as_chunks::<4>().0 {
        if u16::from(texel[0]) + u16::from(texel[1]) + u16::from(texel[2]) != u16::from(texel[3]) {
            return Err(invalid("RGB预乘权重必须严格满足R+G+B=A"));
        }
    }
    Ok(())
}
pub(super) fn digest(width: u32, height: u32, raw: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"XORTCL01");
    hash.update(width.to_le_bytes());
    hash.update(height.to_le_bytes());
    hash.update(raw);
    hash.finalize().into()
}
