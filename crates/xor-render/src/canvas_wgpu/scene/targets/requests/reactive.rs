//! Reactive源与主深度保持相同MSAA；显式max解析禁止硬件平均稀释响应。
use super::{AttachmentRequest, AttachmentRole};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::targets::{AttachmentKey, FrameTargetLayout},
};

pub(super) fn append(layout: FrameTargetLayout, out: &mut Vec<AttachmentRequest>) {
    if !layout.temporal_aa {
        return;
    }
    let extent = [layout.width, layout.height];
    let color = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if layout.scene_sample_count > 1 {
        out.push(AttachmentRequest {
            role: AttachmentRole::ReactiveSource,
            key: AttachmentKey::d2(
                extent,
                wgpu::TextureFormat::R8Unorm,
                layout.scene_sample_count,
                color,
            ),
            label: "Xor TAA multisampled reactive source",
            immutable_zero: false,
        });
    }
    out.push(AttachmentRequest {
        role: AttachmentRole::Reactive,
        key: AttachmentKey::d2(
            extent,
            wgpu::TextureFormat::R8Unorm,
            1,
            color | wgpu::TextureUsages::COPY_SRC,
        ),
        label: "Xor TAA reactive max resolve",
        immutable_zero: false,
    });
}

pub(in crate::canvas_wgpu::scene::targets) fn temporal_bytes(
    layout: FrameTargetLayout,
    enabled: bool,
) -> Result<u64, CanvasRenderError> {
    if !enabled {
        return Ok(0);
    }
    let samples = u64::from(layout.scene_sample_count);
    // 预测深度4(s+1)；1×reactive同源/解析owner，4×则额外收真实源4WH。
    let per_pixel = 4 * (samples + 1) + if samples > 1 { samples + 1 } else { 1 };
    u64::from(layout.width)
        .checked_mul(u64::from(layout.height))
        .and_then(|p| p.checked_mul(per_pixel))
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)
}
