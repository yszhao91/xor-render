//! 相机/预设实际160B逐view slab，沿原target账本和原上传取消日志。
use crate::canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError};
#[derive(Clone)]
pub(super) struct ScreenAoUniform {
    pub(super) buffer: wgpu::Buffer,
    pub(super) stride: u32,
    pub(super) lease: ResourceLease,
    pub(super) scratch: Option<(wgpu::Buffer, ResourceLease)>,
}
pub(super) fn capacity(limits: &wgpu::Limits) -> Result<(u32, u64), CanvasRenderError> {
    let alignment = u64::from(limits.min_uniform_buffer_offset_alignment);
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(CanvasRenderError::InvalidCanvasView {
            view_id: String::new(),
            reason: "SSAO动态Uniform对齐必须是非零二次幂",
        });
    }
    let stride = 160u64
        .div_ceil(alignment)
        .checked_mul(alignment)
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
    let bytes = stride
        .checked_mul(16)
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
    for (resource, required_bytes, max_bytes) in [
        ("SSAO逐view Uniform", bytes, limits.max_buffer_size),
        (
            "SSAO Uniform绑定",
            160,
            limits.max_uniform_buffer_binding_size,
        ),
        ("SSAO动态offset", bytes - stride, u64::from(u32::MAX)),
        (
            "SSAO动态Uniform数",
            1,
            u64::from(limits.max_dynamic_uniform_buffers_per_pipeline_layout),
        ),
        (
            "SSAO采样纹理数",
            3,
            u64::from(limits.max_sampled_textures_per_shader_stage),
        ),
        (
            "SSAO片元Uniform数",
            1,
            u64::from(limits.max_uniform_buffers_per_shader_stage),
        ),
        (
            "SSAO绑定目录",
            4,
            u64::from(limits.max_bindings_per_bind_group),
        ),
        ("SSAO颜色附件数", 1, u64::from(limits.max_color_attachments)),
    ] {
        if required_bytes > max_bytes {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource,
                required_bytes,
                max_bytes,
            });
        }
    }
    let stride =
        u32::try_from(stride).map_err(|_| CanvasRenderError::FrameTargetCapacityOverflow)?;
    Ok((stride, bytes))
}
impl ScreenAoUniform {
    pub(super) fn create(
        device: &wgpu::Device,
        stride: u32,
        lease: ResourceLease,
        scratch: Option<ResourceLease>,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor SSAO paired view uniforms"),
            size: lease.bytes(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            stride,
            lease,
            scratch: scratch.map(|l| {
                (
                    device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Xor AO packed filter rows"),
                        size: l.bytes(),
                        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                        mapped_at_creation: false,
                    }),
                    l,
                )
            }),
        }
    }
}
