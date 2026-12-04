//! 作者RGBA8和可选BC7派生链；派生损坏不能被旧预览fallback掩盖。
use std::sync::Arc;
/// 已解码 RGBA8 纹理的一层 mip。
#[derive(Debug, Clone)]
pub struct RenderTextureMip {
    pub width: u32,
    pub height: u32,
    pub rgba8: Arc<[u8]>,
}

impl PartialEq for RenderTextureMip {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && Arc::ptr_eq(&self.rgba8, &other.rgba8)
    }
}

/// 可由 GPU 缓存按 `(key, revision)` 增量上传的纹理。
#[derive(Debug, Clone)]
pub struct RenderTextureAsset {
    pub key: String,
    pub revision: u64,
    pub srgb: bool,
    /// 显式已完成的mip语义；None保留旧字节域兼容，不由渲染器猜用途或重滤波。
    pub mip_provenance: Option<xor_asset::TextureMipProvenance>,
    pub mips: Vec<RenderTextureMip>,
    /// 保留作者全链；目标压缩产物只通过共享xor-asset合同配对。
    pub cooked_bc7: Option<Arc<xor_asset::CookedBc7Chain>>,
}

impl PartialEq for RenderTextureAsset {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.revision == other.revision
            && self.srgb == other.srgb
            && self.mip_provenance == other.mip_provenance
            && self.mips == other.mips
            && match (&self.cooked_bc7, &other.cooked_bc7) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl RenderTextureAsset {
    pub fn validate(&self) -> Result<(), RenderTextureValidationError> {
        self.validate_mip_provenance()?;
        // Some承诺有效的派生身份；先拒绝坏链，避免raw错误触发旧checker路径。
        if let Some(chain) = &self.cooked_bc7 {
            chain
                .validate_against_author(
                    self.srgb,
                    self.mips
                        .iter()
                        .map(|m| (m.width, m.height, m.rgba8.as_ref())),
                )
                .map_err(|e| RenderTextureValidationError::InvalidCookedBc7(e.to_string()))?;
        }
        self.validate_author()
    }

    /// 冷包预检可缓存已配对的共享派生owner，但每个作者目录仍独立验证。
    pub(in crate::production) fn validate_author(
        &self,
    ) -> Result<(), RenderTextureValidationError> {
        self.validate_mip_provenance()?;
        if self.key.trim().is_empty() {
            return Err(RenderTextureValidationError::EmptyKey);
        }
        if self.mips.is_empty() {
            return Err(RenderTextureValidationError::MissingMipChain);
        }
        let mut expected_width = self.mips[0].width;
        let mut expected_height = self.mips[0].height;
        if expected_width == 0 || expected_height == 0 {
            return Err(RenderTextureValidationError::ZeroExtent(0));
        }
        // NPOT 与矩形按最长边确定可用层数；到 1×1 后不允许继续重复。
        let max_levels = (u32::BITS - expected_width.max(expected_height).leading_zeros()) as usize;
        if self.mips.len() > max_levels {
            return Err(RenderTextureValidationError::InvalidMipExtent(max_levels));
        }
        for (level, mip) in self.mips.iter().enumerate() {
            if mip.width == 0 || mip.height == 0 {
                return Err(RenderTextureValidationError::ZeroExtent(level));
            }
            if mip.width != expected_width || mip.height != expected_height {
                return Err(RenderTextureValidationError::InvalidMipExtent(level));
            }
            // 输入尺寸来自资产，乘积不能在 release 中回绕成看似有效的小 payload。
            let expected_bytes = usize::try_from(mip.width)
                .ok()
                .and_then(|width| {
                    usize::try_from(mip.height)
                        .ok()
                        .and_then(|height| width.checked_mul(height))
                })
                .and_then(|pixels| pixels.checked_mul(4))
                .ok_or(RenderTextureValidationError::InvalidByteLength(level))?;
            if mip.rgba8.len() != expected_bytes {
                return Err(RenderTextureValidationError::InvalidByteLength(level));
            }
            expected_width = (expected_width / 2).max(1);
            expected_height = (expected_height / 2).max(1);
        }
        Ok(())
    }

    /// 来源约定只验证一次；负Y来源已经由Importer转换，不能在GPU再次翻转。
    pub fn validate_mip_provenance(&self) -> Result<(), RenderTextureValidationError> {
        if let Some(provenance) = self.mip_provenance {
            provenance
                .validate(self.srgb)
                .map_err(|e| RenderTextureValidationError::InvalidMipProvenance(e.to_string()))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderTextureValidationError {
    EmptyKey,
    MissingMipChain,
    ZeroExtent(usize),
    InvalidMipExtent(usize),
    InvalidByteLength(usize),
    InvalidCookedBc7(String),
    InvalidMipProvenance(String),
}

impl std::fmt::Display for RenderTextureValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyKey => formatter.write_str("纹理资源键不能为空"),
            Self::MissingMipChain => formatter.write_str("纹理至少需要一个 mip"),
            Self::ZeroExtent(level) => write!(formatter, "纹理 mip {level} 的尺寸为零"),
            Self::InvalidMipExtent(level) => {
                write!(formatter, "纹理 mip {level} 不符合逐级减半规则")
            }
            Self::InvalidByteLength(level) => {
                write!(formatter, "纹理 mip {level} 的 RGBA8 字节数不正确")
            }
            Self::InvalidCookedBc7(reason) => write!(formatter, "纹理BC7派生链无效：{reason}"),
            Self::InvalidMipProvenance(reason) => {
                write!(formatter, "纹理mip来源语义无效：{reason}")
            }
        }
    }
}

impl std::error::Error for RenderTextureValidationError {}
