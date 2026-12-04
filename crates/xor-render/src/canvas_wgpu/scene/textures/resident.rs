//! 材质纹理实际descriptor的逻辑容量；不含暂存padding或驱动heap开销。
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceReservation},
};
#[cfg(test)]
mod tests;
pub(super) const FALLBACK_CAPACITY_BYTES: u64 = 268;

/// 当前实际分配统计；旧版本与未消费预留由统一预算域单独报告。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct ResidentTextureStats {
    pub current_capacity_bytes: u64,
    pub fallback_capacity_bytes: u64,
    pub current_asset_capacity_bytes: u64,
    pub resource_count: u32,
    pub mip_levels: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ResidentTextureLayout {
    pub extent: [u32; 2],
    pub format: wgpu::TextureFormat,
    pub mip_count: u32,
    pub logical_bytes: u64,
}

impl ResidentTextureLayout {
    /// 只收实际创建的mip层；短链、矩形和NPOT均不采用4/3近似。
    pub fn new(
        limits: &wgpu::Limits,
        extent: [u32; 2],
        mip_count: u32,
        format: wgpu::TextureFormat,
    ) -> Result<Self, CanvasRenderError> {
        let invalid = |reason| CanvasRenderError::InvalidSceneMaterial { reason };
        if extent.contains(&0) {
            return Err(invalid("常驻纹理尺寸不能为零"));
        }
        let largest = extent[0].max(extent[1]);
        if largest > limits.max_texture_dimension_2d {
            return Err(invalid("常驻纹理超过设备D2尺寸上限"));
        }
        let blocks = crate::canvas_wgpu::uploads::TextureBlockLayout::for_format(format)
            .filter(|_| {
                !matches!(
                    format,
                    wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rgba32Float
                )
            })
            .ok_or(invalid("常驻材质纹理只接受RGBA8或BC7格式"))?;
        if matches!(
            format,
            wgpu::TextureFormat::Bc7RgbaUnorm | wgpu::TextureFormat::Bc7RgbaUnormSrgb
        ) && extent.iter().any(|axis| !axis.is_multiple_of(4))
        {
            return Err(invalid("BC7第零层两轴必须满足4texel对齐"));
        }
        if mip_count == 0 || mip_count > u32::BITS - largest.leading_zeros() {
            return Err(invalid("常驻纹理mip层数不符合第零层尺寸"));
        }
        let mut logical_bytes = 0_u64;
        for level in 0..mip_count {
            let bytes = blocks
                .logical_bytes([(extent[0] >> level).max(1), (extent[1] >> level).max(1)])
                .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)?;
            logical_bytes = checked_capacity_sum(logical_bytes, bytes)?;
        }
        Ok(Self {
            extent,
            format,
            mip_count,
            logical_bytes,
        })
    }
}

pub(super) fn checked_capacity_sum(a: u64, b: u64) -> Result<u64, CanvasRenderError> {
    a.checked_add(b)
        .ok_or(CanvasRenderError::TextureResourceCapacityOverflow)
}

/// 只准入完整新增，旧cache删除和完成标记不能提前抵扣存活凭证。
pub(super) fn reserve(
    budget: &ResourceBudget,
    bytes: u64,
) -> Result<ResourceReservation, CanvasRenderError> {
    budget.reserve(bytes).map_err(|error| match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "常驻材质纹理",
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => {
            CanvasRenderError::TextureResourceCapacityOverflow
        }
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("reserve不会拆分资源凭证"),
    })
}
