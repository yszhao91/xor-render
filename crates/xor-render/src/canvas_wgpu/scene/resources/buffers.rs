//! 场景 GPU 缓冲容量预检与提交。

use crate::canvas_wgpu::CanvasRenderError;
use crate::canvas_wgpu::uploads::FrameUploads;

#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct BufferUploadStats {
    pub(in crate::canvas_wgpu::scene) bytes: u64,
    pub(in crate::canvas_wgpu::scene) reallocated: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) struct BufferUploadPlan {
    pub(in crate::canvas_wgpu::scene) required: u64,
    pub(in crate::canvas_wgpu::scene) new_capacity: Option<u64>,
}

pub(in crate::canvas_wgpu::scene) struct BufferUploadTarget<'a> {
    pub(in crate::canvas_wgpu::scene) buffer: &'a mut wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) capacity: &'a mut u64,
    pub(in crate::canvas_wgpu::scene) label: &'static str,
    pub(in crate::canvas_wgpu::scene) usage: wgpu::BufferUsages,
}

pub(in crate::canvas_wgpu::scene) fn plan_buffer_upload(
    resource: &'static str,
    required: usize,
    current_capacity: u64,
    max_buffer_size: u64,
) -> Result<BufferUploadPlan, CanvasRenderError> {
    let required = u64::try_from(required).unwrap_or(u64::MAX);
    if required > max_buffer_size {
        return Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource,
            required_bytes: required,
            max_bytes: max_buffer_size,
        });
    }
    let new_capacity = (required > current_capacity).then(|| {
        required
            .checked_next_power_of_two()
            .unwrap_or(required)
            .min(max_buffer_size)
    });
    Ok(BufferUploadPlan {
        required,
        new_capacity,
    })
}

pub(in crate::canvas_wgpu::scene) fn upload_buffer(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    uploads: &mut FrameUploads<'_>,
    target: BufferUploadTarget<'_>,
    bytes: &[u8],
    plan: BufferUploadPlan,
) -> BufferUploadStats {
    if plan.required == 0 {
        return BufferUploadStats::default();
    }
    let mut reallocated = false;
    if let Some(new_capacity) = plan.new_capacity {
        reallocated = true;
        *target.capacity = new_capacity;
        *target.buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(target.label),
            size: *target.capacity,
            usage: target.usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
    }
    uploads.write(encoder, target.buffer, 0, bytes);
    BufferUploadStats {
        bytes: plan.required,
        reallocated,
    }
}
