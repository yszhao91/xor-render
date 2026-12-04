//! 大解码/工作链分配之前计算真实尺寸和保守全活逻辑峰值。
use crate::importers::{
    texture_importer::TextureImportSettings, texture_mip::TextureMipBuildLimits,
};
use xor_base::{XorError, XorResult};
const MAX_BYTES: u64 = 1 << 30;
pub(in crate::importers) struct FilterPlan {
    pub(super) source: [u32; 2],
    pub(super) extents: Vec<[u32; 2]>,
    pub(super) decoded_rgba_bytes: u64,
    /// 冷模型联合准入复用同一算法；不复制mip成本计算。
    pub(in crate::importers) working_peak_bytes: u64,
    pub(in crate::importers) wire_bytes: u64,
}
impl FilterPlan {
    /// 同源多用途在大分配前计入实际typed mip目录；不从wire估计Vec布局。
    pub(in crate::importers) fn mip_count(&self) -> usize {
        self.extents.len()
    }

    pub(in crate::importers) fn new(
        source: [u32; 2],
        decoded_bytes: u64,
        settings: &TextureImportSettings,
        limits: TextureMipBuildLimits,
    ) -> XorResult<Self> {
        settings.mip_recipe.validate_srgb(settings.srgb)?;
        settings
            .normal_statistics
            .validate_recipe(settings.mip_recipe, settings.srgb)?;
        let rgba = bytes(source, 4)?;
        if decoded_bytes < rgba || decoded_bytes > limits.max_decoded_bytes {
            return Err(XorError::message("纹理实际解码容量超过 decoded 预算"));
        }
        let largest = source[0].max(source[1]);
        let base = if settings.max_size != 0 && largest > settings.max_size {
            let axis = |value: u32| -> XorResult<u32> {
                let scaled = u64::from(value)
                    .checked_mul(settings.max_size.into())
                    .ok_or_else(|| XorError::message("纹理 resize 尺寸溢出"))?
                    / u64::from(largest);
                u32::try_from(scaled.max(1)).map_err(|_| XorError::message("纹理 resize 超过 u32"))
            };
            [axis(source[0])?, axis(source[1])?]
        } else {
            source
        };
        let mut extents = vec![base];
        if settings.generate_mipmaps {
            let mut size = base;
            while size != [1, 1] {
                size = [(size[0] / 2).max(1), (size[1] / 2).max(1)];
                extents.push(size);
            }
        }
        let mut author = 0u64;
        let coverage = matches!(
            settings.mip_recipe,
            crate::TextureMipRecipe::Color {
                alpha: crate::TextureAlphaFilter::CutoffCoverage { .. }
            }
        );
        // 排序只在实际生成层运行：base未resize保持原字节，不创建coverage scratch。
        let mut work = bytes(base, if coverage && base != source { 40 } else { 32 })?;
        for (index, &size) in extents.iter().enumerate() {
            author = author
                .checked_add(bytes(size, 4)?)
                .ok_or_else(budget_error)?;
            let next = extents
                .get(index + 1)
                .map_or(Ok(0), |size| bytes(*size, if coverage { 40 } else { 32 }))?;
            work = work.max(
                bytes(size, 32)?
                    .checked_add(next)
                    .ok_or_else(budget_error)?,
            );
        }
        let parameters = crate::TextureMipProvenance::for_recipe(settings.mip_recipe)?
            .wire_parameters()
            .is_some();
        let overhead = (18u64 + if parameters { 8 } else { 0 })
            .checked_add(extents.len() as u64 * 16)
            .ok_or_else(budget_error)?;
        let mut wire = author.checked_add(overhead).ok_or_else(budget_error)?;
        if settings.format == crate::TextureFormat::Bc7 {
            wire = wire
                .checked_add(100 + extents.len() as u64 * 16)
                .ok_or_else(budget_error)?;
            for &size in &extents {
                wire = wire
                    .checked_add(crate::importers::texture_bc7::byte_len(
                        size[0], size[1], true,
                    )?)
                    .ok_or_else(budget_error)?;
            }
        }
        let moments = settings.normal_statistics == crate::TextureNormalStatistics::MomentsV1;
        if moments && rgba > MAX_BYTES {
            return Err(XorError::message("法线矩原源RGBA超过原1GiB容量"));
        }
        let statistics_bytes = if moments {
            extents.iter().try_fold(0u64, |total, &size| {
                total.checked_add(bytes(size, 16)?).ok_or_else(budget_error)
            })?
        } else {
            0
        };
        if moments {
            wire = wire
                .checked_add(statistics_bytes)
                .and_then(|n| n.checked_add(144 + extents.len() as u64 * 24))
                .ok_or_else(budget_error)?;
        }
        if wire > MAX_BYTES {
            return Err(XorError::message("新 mip 作者完整载荷超过 1GiB"));
        }
        // 4KiB保守覆盖有界目录/循环scratch；不宣称分配器/解码器内部RSS上限。
        let mut peak = decoded_bytes
            .checked_add(author)
            .and_then(|n| n.checked_add(work))
            .and_then(|n| n.checked_add(4096))
            .ok_or_else(budget_error)?;
        if moments {
            // 两面成品与Vec→Arc单面短暂副本都计费；最终wire编码另与payload同活。
            peak = peak
                .checked_add(statistics_bytes)
                .and_then(|n| n.checked_add(bytes(base, 8).ok()?))
                .ok_or_else(budget_error)?;
            peak = peak.max(
                wire.checked_mul(2)
                    .and_then(|n| n.checked_add(4096))
                    .ok_or_else(budget_error)?,
            );
        }
        if peak > limits.max_working_bytes {
            return Err(budget_error());
        }
        Ok(Self {
            source,
            extents,
            decoded_rgba_bytes: rgba,
            working_peak_bytes: peak,
            wire_bytes: wire,
        })
    }
}
fn bytes(size: [u32; 2], unit: u64) -> XorResult<u64> {
    if size.contains(&0) {
        return Err(XorError::message("纹理尺寸不能为零"));
    }
    u64::from(size[0])
        .checked_mul(size[1].into())
        .and_then(|n| n.checked_mul(unit))
        .ok_or_else(|| XorError::message("纹理 checked 容量溢出"))
}
fn budget_error() -> XorError {
    XorError::message("纹理未量化 mip 工作链超过 working 预算或容量溢出")
}
