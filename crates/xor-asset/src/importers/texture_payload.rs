//! 保留原 RGBA 作者链；可选 BC7 派生使用独立明确版本，不重解释旧字节。
use super::texture_bc7::{check_chain, CookedBc7Chain};
use std::sync::Arc;
use xor_base::XorResult;
pub(in crate::importers) mod codec;
#[cfg(test)]
mod quality_tests;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureMipPayload {
    pub width: u32,
    pub height: u32,
    pub rgba8: Arc<[u8]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexturePayload {
    pub srgb: bool,
    pub mips: Vec<TextureMipPayload>,
    /// 派生与完整作者链配对；无provenance时None保持10、Some保持11。
    pub cooked_bc7: Option<Arc<CookedBc7Chain>>,
    /// None保持原10/11；显式过滤已完成时使用12并保存单权威语义。
    pub mip_provenance: Option<super::texture_mip::TextureMipProvenance>,
    /// 原源法线矩侧载；None保持10/11/12，Some严格选择13且必须匹配作者。
    pub normal_statistics: Option<Arc<super::normal_moments::NormalMomentChain>>,
}

impl TexturePayload {
    pub fn new(srgb: bool, width: u32, height: u32, mip_bytes: Vec<Vec<u8>>) -> XorResult<Self> {
        if mip_bytes.is_empty() || mip_bytes.len() > 32 {
            return Err(xor_base::XorError::message("纹理 mip 数量无效"));
        }
        let mut size = (width, height);
        let mut borrowed = Vec::with_capacity(mip_bytes.len());
        for bytes in &mip_bytes {
            borrowed.push((size.0, size.1, bytes.len()));
            size = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        }
        check_chain(borrowed, false)?;
        size = (width, height);
        let mut mips = Vec::with_capacity(mip_bytes.len().min(32));
        for bytes in mip_bytes {
            mips.push(TextureMipPayload {
                width: size.0,
                height: size.1,
                rgba8: Arc::from(bytes),
            });
            size = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        }
        let payload = Self {
            srgb,
            mips,
            cooked_bc7: None,
            mip_provenance: None,
            normal_statistics: None,
        };
        payload.validate()?;
        Ok(payload)
    }

    /// 原生编码前纯预检完整 RGBA+BC7+目录联合载荷，避免必然被 codec 拒绝的工作。
    pub fn validate_bc7_cook_capacity(&self) -> XorResult<()> {
        self.validate()?;
        let statistics = self
            .normal_statistics
            .as_ref()
            .map_or(Ok(0), |s| s.encoded_len())?;
        let mut total = statistics
            + self
                .mip_provenance
                .and_then(super::texture_mip::TextureMipProvenance::wire_parameters)
                .map_or(0, |_| 8)
            + if self.mip_provenance.is_some() {
                118
            } else {
                113
            }
            + self.mips.len() as u64 * 32;
        for mip in &self.mips {
            let blocks = super::texture_bc7::byte_len(mip.width, mip.height, true)?;
            total = total
                .checked_add(mip.rgba8.len() as u64)
                .and_then(|n| n.checked_add(blocks))
                .filter(|n| *n <= super::texture_bc7::MAX_BYTES)
                .ok_or_else(|| xor_base::XorError::message("BC7 Cook 联合载荷超过 1GiB"))?;
        }
        Ok(())
    }

    /// 冷边界校验作者链与派生链；稳态渲染不重复摘要扫描。
    pub fn validate(&self) -> XorResult<()> {
        if let Some(provenance) = self.mip_provenance {
            provenance.validate(self.srgb)?;
        }
        check_chain(
            self.mips.iter().map(|m| (m.width, m.height, m.rgba8.len())),
            false,
        )?;
        if let Some(chain) = &self.cooked_bc7 {
            chain.validate_against_author(
                self.srgb,
                self.mips
                    .iter()
                    .map(|m| (m.width, m.height, m.rgba8.as_ref())),
            )?;
        }
        if let Some(statistics) = &self.normal_statistics {
            statistics.validate_against_author(
                self.srgb,
                self.mip_provenance,
                self.mips
                    .iter()
                    .map(|m| (m.width, m.height, m.rgba8.as_ref())),
            )?;
        }
        Ok(())
    }
}
