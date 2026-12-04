//! 版本、源证明与两RGBA16F面；缺统计不改变任何旧作者载荷。
use crate::{TextureMipProvenance, TextureMipRecipe, TextureNormalY};
use std::sync::Arc;
use xor_base::{XorError, XorResult};

/// 显式冷导入统计选择；不猜用途、不自动重Cook旧资源。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TextureNormalStatistics {
    #[default]
    Disabled,
    MomentsV1,
}
impl TextureNormalStatistics {
    /// 只接受规范metadata值；缺省和disabled都规范化为无键。
    pub fn from_metadata(value: Option<&str>) -> XorResult<Self> {
        match value {
            None | Some("disabled") => Ok(Self::Disabled),
            Some("moments-v1") => Ok(Self::MomentsV1),
            Some(_) => Err(XorError::message(
                "normal_statistics必须为disabled或moments-v1",
            )),
        }
    }
    pub const fn metadata_value(self) -> Option<&'static str> {
        match self {
            Self::Disabled => None,
            Self::MomentsV1 => Some("moments-v1"),
        }
    }
    /// 统计只支持原显式线性切线法线配方，不限制作者normal.scale。
    pub fn validate_recipe(self, recipe: TextureMipRecipe, srgb: bool) -> XorResult<()> {
        if self == Self::MomentsV1
            && (srgb || !matches!(recipe, TextureMipRecipe::TangentNormal { .. }))
        {
            return Err(XorError::message("法线矩需要显式TangentNormal及线性纹理"));
        }
        Ok(())
    }
}

/// 整个原源的冷证明及信息标签；两半球位互斥，0不能伪称正/负半球。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NormalMomentFlags(u8);
impl NormalMomentFlags {
    pub fn from_bits(bits: u8) -> XorResult<Self> {
        if bits & !31 != 0 || bits & 3 == 3 {
            return Err(XorError::message("法线矩来源flags未知或半球互斥失败"));
        }
        Ok(Self(bits))
    }
    pub const fn bits(self) -> u8 {
        self.0
    }
    pub const fn whole_source_positive_z(self) -> bool {
        self.0 & 1 != 0
    }
    pub const fn whole_source_negative_z(self) -> bool {
        self.0 & 2 != 0
    }
    pub const fn has_degenerate_source(self) -> bool {
        self.0 & 4 != 0
    }
    /// 原源统计某级m长度小于.5的信息，不是损坏判据或GPU有效位。
    pub const fn has_incoherent_mip(self) -> bool {
        self.0 & 8 != 0
    }
    /// 原源全部RGB相同的充分证明；alpha不参与单位方向。
    pub const fn constant_direction(self) -> bool {
        self.0 & 16 != 0
    }
}

/// 算法身份、同次原解码源与作者链配对；摘要不宣称统计数学精确。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalMomentProvenance {
    pub version: u16,
    pub source_extent: [u32; 2],
    pub source_y: TextureNormalY,
    pub flags: NormalMomentFlags,
    /// 已统一+Y的原解码RGBA摘要；resize前，外层Cook receipt另持文件证明。
    pub source_digest: [u8; 32],
    pub author_mips_digest: [u8; 32],
    pub moments_digest: [u8; 32],
    pub algorithm_fingerprint: [u8; 32],
}

/// 单层两RGBA16F字节面，均little-endian binary16，长度分别为8WH。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalMomentMip {
    pub width: u32,
    pub height: u32,
    /// [mx,my,mz,Qxx]；m从原单位方向加权，不重归一。
    pub mean_qxx: Arc<[u8]>,
    /// [Qyy,Qxy,Qxz,Qyz]；Qzz=1−Qxx−Qyy仅在半浮误差范围内有效。
    pub qyy_cross: Arc<[u8]>,
}

/// 与原作者RGBA链同extent/层数的统计侧载；Some是严格有效性承诺。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalMomentChain {
    pub provenance: NormalMomentProvenance,
    pub mips: Vec<NormalMomentMip>,
}
impl NormalMomentChain {
    /// 冷验证完整数值/版本/摘要，不拒绝合法广分布或均值相消。
    pub fn validate(&self) -> XorResult<()> {
        super::validation::owned(self)
    }
    /// 作者摘要、语义和尺寸共同配对；不能将无证明旧mip冒充原统计。
    pub fn validate_against_author<'a>(
        &self,
        srgb: bool,
        recipe: Option<TextureMipProvenance>,
        author: impl IntoIterator<Item = (u32, u32, &'a [u8])>,
    ) -> XorResult<()> {
        self.validate()?;
        super::validation::against_author(
            &self.provenance,
            self.mips.iter().map(|m| (m.width, m.height)),
            srgb,
            recipe,
            author,
        )
    }
    /// 两面实际逻辑载荷，不含目录、CPU临时scratch或GPU驱动开销。
    pub fn logical_bytes(&self) -> XorResult<u64> {
        self.mips.iter().try_fold(0u64, |total, mip| {
            total
                .checked_add(
                    super::validation::byte_len(mip.width, mip.height)?
                        .checked_mul(2)
                        .ok_or_else(|| XorError::message("法线矩容量溢出"))?,
                )
                .ok_or_else(|| XorError::message("法线矩容量溢出"))
        })
    }
    pub(in crate::importers) fn encoded_len(&self) -> XorResult<u64> {
        self.logical_bytes()?
            .checked_add(144 + 24 * self.mips.len() as u64)
            .ok_or_else(|| XorError::message("法线矩wire容量溢出"))
    }
}
