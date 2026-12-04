//! 内部预测深度第五解析附件的实际Device门；未请求TAA不加任何限制。
use crate::{canvas::CanvasAuxiliaryOutputs, canvas_wgpu::CanvasRenderError};

pub(super) fn validate(
    limits: &wgpu::Limits,
    outputs: CanvasAuxiliaryOutputs,
    temporal_aa: bool,
) -> Result<(), CanvasRenderError> {
    if !temporal_aa {
        return Ok(());
    }
    assert!(outputs.depth && outputs.object_id && outputs.motion_vectors);
    let formats = [
        Some(wgpu::TextureFormat::R32Float),
        outputs
            .normal_roughness
            .then_some(wgpu::TextureFormat::Rgba16Float),
        Some(wgpu::TextureFormat::R32Uint),
        Some(wgpu::TextureFormat::Rgba16Float),
        Some(wgpu::TextureFormat::R32Float),
    ];
    let bytes = formats.into_iter().flatten().fold(0_u32, |bytes, format| {
        bytes.next_multiple_of(format.target_component_alignment().unwrap())
            + format.target_pixel_byte_cost().unwrap()
    });
    for (limit, required, available) in [
        (
            "max_color_attachments",
            5,
            u64::from(limits.max_color_attachments),
        ),
        (
            "max_color_attachment_bytes_per_sample",
            u64::from(bytes),
            u64::from(limits.max_color_attachment_bytes_per_sample),
        ),
        (
            "max_sampled_textures_per_shader_stage",
            10,
            u64::from(limits.max_sampled_textures_per_shader_stage),
        ),
        (
            "max_bindings_per_bind_group",
            11,
            u64::from(limits.max_bindings_per_bind_group),
        ),
        (
            "max_uniform_buffer_binding_size",
            256,
            limits.max_uniform_buffer_binding_size,
        ),
    ] {
        if available < required {
            return Err(CanvasRenderError::UnsupportedTemporalAa {
                limit,
                required,
                available,
            });
        }
    }
    Ok(())
}
