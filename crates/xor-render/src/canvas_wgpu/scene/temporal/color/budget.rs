//! 两组颜色/深度/身份/覆盖纹理与late Uniform的全活费用；不能预支旧版本释放。
use super::super::budget::overflow;
use super::abi::UNIFORM_BYTES;
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    CanvasRenderError,
};

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene::temporal) struct ColorLayout {
    pub extent: [u32; 2],
    pub texture_bytes: [u64; 4],
    pub transport: Option<([u32; 2], u64)>,
    pub view_stride: u64,
    pub view_bytes: u64,
}
impl ColorLayout {
    pub(super) fn new(limits: &wgpu::Limits, extent: [u32; 2]) -> Result<Self, CanvasRenderError> {
        if extent.contains(&0)
            || extent
                .iter()
                .any(|side| *side > limits.max_texture_dimension_2d)
        {
            return Err(CanvasRenderError::FrameTargetCapacityOverflow);
        }
        let pixels = u64::from(extent[0])
            .checked_mul(u64::from(extent[1]))
            .ok_or_else(overflow)?;
        let color = pixels.checked_mul(8).ok_or_else(overflow)?;
        let scalar = pixels.checked_mul(4).ok_or_else(overflow)?;
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(overflow());
        }
        let view_stride = UNIFORM_BYTES
            .div_ceil(alignment)
            .checked_mul(alignment)
            .ok_or_else(overflow)?;
        let view_bytes = view_stride.checked_mul(16).ok_or_else(overflow)?;
        if view_bytes > limits.max_buffer_size
            || UNIFORM_BYTES > limits.max_uniform_buffer_binding_size
            || view_stride * 15 > u64::from(u32::MAX)
        {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "TAA late Uniform",
                required_bytes: view_bytes,
                max_bytes: limits.max_buffer_size,
            });
        }
        Ok(Self {
            extent,
            texture_bytes: [color, scalar, scalar, pixels],
            transport: None,
            view_stride,
            view_bytes,
        })
    }
    /// 云光程独占半宽高，右侧预留同帧 256² 云影。小视口及奇数边界不越过宿主。
    pub(super) fn with_transport(mut self) -> Self {
        let [w, h] = self.extent;
        let x = w.div_ceil(2) + if w >= 1024 && h >= 512 { 256 } else { 0 };
        let y = h.div_ceil(2);
        // 新尺寸不大于已通过 checked_mul 的宿主颜色面。
        self.transport = Some(([x, y], u64::from(x) * u64::from(y) * 8));
        self
    }
    pub(super) fn target_bytes(self) -> Result<u64, CanvasRenderError> {
        self.texture_bytes
            .into_iter()
            .chain(self.transport.map(|(_, bytes)| bytes))
            .try_fold(self.view_bytes, |total, bytes| {
                bytes
                    .checked_mul(2)
                    .and_then(|twice| total.checked_add(twice))
                    .ok_or_else(overflow)
            })
    }
}
pub(super) struct ColorLeases {
    pub input: [ResourceLease; 4],
    pub candidate: [ResourceLease; 4],
    pub uniform: ResourceLease,
    pub transport: Option<[ResourceLease; 2]>,
}
impl ColorLeases {
    pub(super) fn admit(
        layout: ColorLayout,
        budget: &ResourceBudget,
        pool: &mut crate::canvas_wgpu::scene::targets::AttachmentPool,
    ) -> Result<Self, CanvasRenderError> {
        let bytes = layout.target_bytes()?;
        let mut reserve = pool.reserve(budget, bytes).map_err(|error| match error {
            ResourceBudgetError::Capacity {
                required_bytes,
                limit_bytes,
            } => CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "全部活TAA历史纹理和Uniform",
                requested_bytes: bytes,
                reserved_bytes: required_bytes - bytes,
                max_bytes: limit_bytes,
            },
            _ => overflow(),
        })?;
        // 四个冻结格式构成同一联合计划；上一覆盖不能藏在颜色alpha或身份bits内。
        let mut row = || -> Result<[ResourceLease; 4], CanvasRenderError> {
            Ok([
                reserve
                    .lease(layout.texture_bytes[0])
                    .map_err(|_| overflow())?,
                reserve
                    .lease(layout.texture_bytes[1])
                    .map_err(|_| overflow())?,
                reserve
                    .lease(layout.texture_bytes[2])
                    .map_err(|_| overflow())?,
                reserve
                    .lease(layout.texture_bytes[3])
                    .map_err(|_| overflow())?,
            ])
        };
        let input = row()?;
        let candidate = row()?;
        let uniform = reserve.lease(layout.view_bytes).map_err(|_| overflow())?;
        Ok(Self {
            input,
            candidate,
            uniform,
            transport: if let Some((_, bytes)) = layout.transport {
                Some([
                    reserve.lease(bytes).map_err(|_| overflow())?,
                    reserve.lease(bytes).map_err(|_| overflow())?,
                ])
            } else {
                None
            },
        })
    }
}
