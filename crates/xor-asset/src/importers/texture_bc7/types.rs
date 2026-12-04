use crate::TexturePayload;
use std::sync::Arc;
use xor_base::XorResult;

/// 一层原作者尺寸的 BC7 块；每块 4×4 像素、16 字节，不改变作者 mip 尺寸。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bc7Mip {
    pub width: u32,
    pub height: u32,
    pub blocks: Arc<[u8]>,
}

/// 作者内容、实际编码配方和实际块内容共同确定的派生链。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookedBc7Chain {
    pub author_mips_digest: [u8; 32],
    pub encoder_profile_fingerprint: [u8; 32],
    pub encoded_payload_digest: [u8; 32],
    pub mips: Vec<Bc7Mip>,
}

/// 编辑器冷 Cook 的安全编码接口；默认资产与运行时只消费数据。
pub trait Bc7Encoder: Send + Sync {
    fn encode(&self, author: &TexturePayload, quality: u8) -> XorResult<CookedBc7Chain>;
    /// 实际SDK/构建参数/编码配方的稳定身份；未知仅禁止BC7产物复用，不拒绝冷Cook。
    fn producer_fingerprint(&self) -> Option<[u8; 32]> {
        None
    }
}

impl CookedBc7Chain {
    /// 在冷边界逐层核对作者链、块长度以及两种内容摘要，不复制作者字节。
    pub fn validate_against_author<'a>(
        &self,
        srgb: bool,
        mips: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
    ) -> XorResult<()> {
        let author = super::validation::author_slices(mips)?;
        super::validation::check_chain(
            self.mips
                .iter()
                .map(|mip| (mip.width, mip.height, mip.blocks.len())),
            true,
        )?;
        if author.len() != self.mips.len()
            || author
                .iter()
                .zip(&self.mips)
                .any(|((w, h, _), mip)| *w != mip.width || *h != mip.height)
        {
            return Err(xor_base::XorError::message(
                "BC7 派生链与作者 mip 目录不一致",
            ));
        }
        if super::author_digest(srgb, author)? != self.author_mips_digest {
            return Err(xor_base::XorError::message("BC7 作者内容摘要不匹配"));
        }
        if super::encoded_payload_digest(&self.mips)? != self.encoded_payload_digest {
            return Err(xor_base::XorError::message("BC7 块内容摘要不匹配"));
        }
        Ok(())
    }
}
