//! 不变View值映射到原target账本；viewport变化才换Uniform，不逐帧上传固定值。
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, views::FrameViewsPlan, CanvasRenderError,
};
use std::sync::Arc;
use xor_asset::{ScenePostViewUniform, SCENE_POST_VIEW_BYTES};
pub(in crate::canvas_wgpu) type ViewRows = [Option<ScenePostViewUniform>; 16];
pub(super) fn rows(views: &FrameViewsPlan, extent: [u32; 2]) -> ViewRows {
    let mut rows = [None; 16];
    for v in views.views() {
        if matches!(
            v.profile,
            crate::canvas::RenderCanvasProfile::Scene3D | crate::canvas::RenderCanvasProfile::Game
        ) {
            rows[v.output_slot as usize] = Some(ScenePostViewUniform {
                rect: [v.rect.x, v.rect.y, v.rect.width, v.rect.height],
                atlas_extent: extent,
            });
        }
    }
    rows
}
pub(super) fn capacity(limits: &wgpu::Limits) -> Result<(u64, u64), CanvasRenderError> {
    let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(CanvasRenderError::FrameTargetCapacityOverflow);
    }
    let stride = SCENE_POST_VIEW_BYTES
        .div_ceil(alignment)
        .checked_mul(alignment)
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
    let size = stride
        .checked_mul(16)
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
    if size > limits.max_buffer_size
        || SCENE_POST_VIEW_BYTES > limits.max_uniform_buffer_binding_size
    {
        return Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "ScenePost逐View Uniform",
            required_bytes: size,
            max_bytes: limits.max_buffer_size,
        });
    }
    Ok((stride, size))
}
pub(in crate::canvas_wgpu) struct ViewUniform {
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
    pub stride: u64,
    pub rows: ViewRows,
}
impl ViewUniform {
    pub fn create(
        device: &wgpu::Device,
        stride: u64,
        lease: ResourceLease,
        rows: ViewRows,
    ) -> Arc<Self> {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor immutable ScenePost views"),
            size: lease.bytes(),
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        {
            let mut bytes = buffer.slice(..).get_mapped_range_mut();
            bytes.slice(..).fill(0);
            for (slot, value) in rows.iter().enumerate() {
                if let Some(value) = value {
                    let offset = slot * stride as usize;
                    bytes
                        .slice(offset..offset + SCENE_POST_VIEW_BYTES as usize)
                        .copy_from_slice(&value.encode());
                }
            }
        }
        buffer.unmap();
        Arc::new(Self {
            buffer,
            lease,
            stride,
            rows,
        })
    }
}
