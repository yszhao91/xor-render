//! 逐视图Uniform的真实Buffer与原始收费凭证；动态偏移按获准设备计算。
use super::{MAX_VIEWPORTS, SCENE_PARAMS_SIZE};
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, uploads::FrameUploads, CanvasRenderError,
};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug)]
pub(super) struct ViewUniformLayout {
    stride: u64,
    bytes: u64,
}

impl ViewUniformLayout {
    /// 纯描述预检；Buffer、PSO与任何业务缓存创建之前执行。
    pub(super) fn plan(limits: &wgpu::Limits) -> Result<Self, CanvasRenderError> {
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "设备Uniform动态偏移对齐必须为非零二次幂",
            });
        }
        if limits.max_uniform_buffer_binding_size < SCENE_PARAMS_SIZE
            || limits.max_dynamic_uniform_buffers_per_pipeline_layout == 0
            || limits.max_uniform_buffers_per_shader_stage == 0
        {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "逐视图Scene Uniform绑定",
                required_bytes: SCENE_PARAMS_SIZE,
                max_bytes: limits.max_uniform_buffer_binding_size,
            });
        }
        let stride = SCENE_PARAMS_SIZE.div_ceil(alignment) * alignment;
        let bytes = stride
            .checked_mul(MAX_VIEWPORTS as u64)
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        if bytes > limits.max_buffer_size || stride * (MAX_VIEWPORTS as u64 - 1) > u32::MAX as u64 {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "逐视图Scene Uniform slab",
                required_bytes: bytes,
                max_bytes: limits.max_buffer_size.min(u32::MAX as u64),
            });
        }
        Ok(Self { stride, bytes })
    }

    pub(super) fn bytes(self) -> u64 {
        self.bytes
    }
}

/// 每次克隆保留真实句柄及同一票据；不得导出可独立长期持有的裸Buffer。
#[derive(Clone, Debug)]
pub(super) struct ViewUniforms {
    /// 与同槽 SceneParams 同步写入。资格随视图、天气与灯光逐帧更新。
    /// 同槽 SceneParams 的作者清屏色，线性 RGB 与独立 alpha。
    pub(super) clear: [[f32; 4]; MAX_VIEWPORTS],
    pub(super) sun_only: [bool; MAX_VIEWPORTS],
    buffer: wgpu::Buffer,
    layout: ViewUniformLayout,
    lease: ResourceLease,
}

impl ViewUniforms {
    pub(super) fn new(
        device: &wgpu::Device,
        layout: ViewUniformLayout,
        lease: ResourceLease,
    ) -> Self {
        assert_eq!(
            layout.bytes(),
            lease.bytes(),
            "实际Uniform与预准入描述必须配对"
        );
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor owned per-view scene uniforms"),
            size: layout.bytes(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            clear: [[0.; 4]; MAX_VIEWPORTS],
            sun_only: [false; MAX_VIEWPORTS],
            buffer,
            layout,
            lease,
        }
    }

    pub(super) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }
    pub(super) fn capacity_bytes(&self) -> u64 {
        self.layout.bytes
    }
    pub(super) fn offset(&self, slot: u32) -> u32 {
        assert!((slot as usize) < MAX_VIEWPORTS);
        (u64::from(slot) * self.layout.stride) as u32
    }
    pub(super) fn retain_read(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.lease.clone());
    }
    pub(super) fn retain_copy(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_resource(self.lease.clone());
    }
    pub(super) fn same_resources(&self, other: &Self) -> bool {
        self.buffer == other.buffer && self.lease.same_allocation(&other.lease)
    }
}
