//! 实际descriptor与动态地址的纯checked预检；不创建Buffer、不抬预算。
use crate::canvas_wgpu::CanvasRenderError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) enum ShadowUniformKind {
    Csm,
    Selector,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct ShadowUniformLayout {
    pub(super) kind: ShadowUniformKind,
    pub(super) stride: u64,
    pub(super) rows: u32,
    pub(super) bytes: u64,
}
impl ShadowUniformLayout {
    pub(in crate::canvas_wgpu::scene) fn plan(
        limits: &wgpu::Limits,
        kind: ShadowUniformKind,
        rows: u32,
    ) -> Result<Self, CanvasRenderError> {
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        if alignment == 0 || !alignment.is_power_of_two() || rows == 0 || rows > 16 {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "CSM Uniform行数与动态对齐无效",
            });
        }
        let size = match kind {
            ShadowUniformKind::Csm => 400_u64,
            ShadowUniformKind::Selector => 16,
        };
        if size > limits.max_uniform_buffer_binding_size {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "CSM实际Uniform绑定",
                required_bytes: size,
                max_bytes: limits.max_uniform_buffer_binding_size,
            });
        }
        let stride = size
            .div_ceil(alignment)
            .checked_mul(alignment)
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let bytes = stride
            .checked_mul(u64::from(rows))
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let last = stride
            .checked_mul(u64::from(rows - 1))
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        if bytes > limits.max_buffer_size || last > u64::from(u32::MAX) {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "CSM实际Uniform slab/动态地址",
                required_bytes: bytes,
                max_bytes: limits.max_buffer_size.min(u64::from(u32::MAX)),
            });
        }
        Ok(Self {
            kind,
            stride,
            rows,
            bytes,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn bytes(self) -> u64 {
        self.bytes
    }
    pub(super) fn binding_size(self) -> u64 {
        match self.kind {
            ShadowUniformKind::Csm => 400,
            ShadowUniformKind::Selector => 16,
        }
    }
    pub(super) fn offset(self, row: u32) -> u32 {
        assert!(row < self.rows, "Uniform只能借获准行");
        (u64::from(row) * self.stride) as u32
    }
}
