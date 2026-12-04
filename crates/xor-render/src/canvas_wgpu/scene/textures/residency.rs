//! 只选择已有作者层；物理第零层与作者第零层的身份/导数尺度分别保留。
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{MaterialTextureResidencyPolicy, RenderTextureAsset},
};

#[derive(Clone, Copy, Debug)]
pub(super) struct TextureResidency {
    pub extent: [u32; 2],
    pub source_extent: [u32; 2],
    pub source_mip_count: usize,
    pub first_source_mip: u32,
    pub mip_count: usize,
    pub sampling_scale: [f32; 2],
}

impl TextureResidency {
    /// 调用方已验证完整作者链；设备只限制最终实际分配，不能先拒绝可行的尾层。
    pub(super) fn select(
        asset: &RenderTextureAsset,
        limits: &wgpu::Limits,
        policy: MaterialTextureResidencyPolicy,
    ) -> Result<Self, CanvasRenderError> {
        let invalid = |reason| CanvasRenderError::InvalidTextureResidency {
            texture_key: asset.key.clone(),
            reason,
        };
        policy.validate().map_err(invalid)?;
        let base = asset.mips.first().expect("必须先校验完整作者链");
        let first = match policy {
            MaterialTextureResidencyPolicy::Full => {
                if base.width.max(base.height) > limits.max_texture_dimension_2d {
                    return Err(invalid(
                        "作者第零层超过实际Device尺寸上限，Full不能静默降级",
                    ));
                }
                0
            }
            MaterialTextureResidencyPolicy::Auto => {
                return Err(invalid(
                    "Auto必须使用原缓存获准的真实候选尾，不能冒充固定质量",
                ));
            }
            MaterialTextureResidencyPolicy::MaxDimension(maximum) => {
                let cap = maximum.min(limits.max_texture_dimension_2d);
                asset
                    .mips
                    .iter()
                    .position(|mip| mip.width.max(mip.height) <= cap)
                    .ok_or_else(|| invalid("作者已有mip链缺少满足最大驻留尺寸的层"))?
            }
        };
        Self::at_first(asset, limits, first)
    }

    /// 已验证作者链的精确尾；由自动纯计划指定，不借最大尺寸猜首层。
    pub(super) fn at_first(
        asset: &RenderTextureAsset,
        limits: &wgpu::Limits,
        first: usize,
    ) -> Result<Self, CanvasRenderError> {
        let invalid = |reason| CanvasRenderError::InvalidTextureResidency {
            texture_key: asset.key.clone(),
            reason,
        };
        let base = asset.mips.first().expect("完整作者链已验证");
        let mip = asset
            .mips
            .get(first)
            .ok_or_else(|| invalid("作者尾首层越界"))?;
        if mip.width.max(mip.height) > limits.max_texture_dimension_2d {
            return Err(invalid("真实作者尾超过Device尺寸"));
        }
        let first_source_mip =
            u32::try_from(first).map_err(|_| invalid("作者mip序号超出GPU地址接口"))?;
        let power = 1_u64
            .checked_shl(first_source_mip)
            .ok_or_else(|| invalid("作者mip缩放算术溢出"))?;
        let source_extent = [base.width, base.height];
        let extent = [mip.width, mip.height];
        // NPOT的floor和短轴饱和不等于简单2^first；不改UV，仅校正texel导数。
        let sampling_scale = std::array::from_fn(|axis| {
            (f64::from(source_extent[axis]) / (power as f64 * f64::from(extent[axis]))) as f32
        });
        if sampling_scale
            .iter()
            .any(|scale| !scale.is_finite() || *scale <= 0.0)
        {
            return Err(invalid("纹理驻留导数尺度必须有限且为正"));
        }
        Ok(Self {
            extent,
            source_extent,
            source_mip_count: asset.mips.len(),
            first_source_mip,
            mip_count: asset.mips.len() - first,
            sampling_scale,
        })
    }
}
