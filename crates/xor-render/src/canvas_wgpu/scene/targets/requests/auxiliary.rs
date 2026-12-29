//! 辅助屏幕atlas只在真实请求时创建；TAA的预测旧深度不是公开AOV开关。
use super::{AttachmentRequest, AttachmentRole};
use crate::canvas::CanvasAuxiliaryOutputs;
use crate::canvas_wgpu::{
    scene::targets::{AttachmentKey, FrameTargetLayout, DEPTH_FORMAT, HDR_FORMAT},
    CanvasRenderError,
};

pub(super) fn append(layout: FrameTargetLayout, out: &mut Vec<AttachmentRequest>) {
    use AttachmentRole::*;
    let extent = [layout.width, layout.height];
    let color = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let mut add = |role, size, format, samples, usage, label, zero| {
        out.push(AttachmentRequest {
            role,
            key: AttachmentKey::d2(size, format, samples, usage),
            label,
            immutable_zero: zero,
        });
    };
    if layout.wind_ids {
        add(
            WindVisibility,
            extent,
            wgpu::TextureFormat::Rg32Uint,
            1,
            color,
            "Xor wind instance and primitive",
            false,
        );
    }
    if layout.surface_memo || layout.split {
        for i in 0..if layout.deferred {
            4
        } else if layout.split {
            2
        } else {
            3
        } {
            add(
                SurfaceMemo(i),
                extent,
                wgpu::TextureFormat::Rgba32Float,
                1,
                color,
                "Xor same-frame opaque material",
                false,
            );
        }
    }
    let outputs = layout.auxiliary_outputs;
    if !outputs.is_empty() {
        if !layout.shared_surface_depth() {
            add(
                AuxiliaryDepthSource,
                extent,
                DEPTH_FORMAT,
                layout.scene_sample_count,
                color,
                "Xor auxiliary depth source",
                false,
            );
        }
        if outputs.normal_roughness {
            add(
                AuxiliaryNormalSource,
                extent,
                HDR_FORMAT,
                layout.scene_sample_count,
                color,
                "Xor auxiliary normal source",
                false,
            );
        }
        if outputs.object_id && !layout.direct_id {
            add(
                AuxiliaryIdSource,
                extent,
                wgpu::TextureFormat::Rg16Uint,
                layout.scene_sample_count,
                color,
                "Xor auxiliary object identity source",
                false,
            );
        }
        if outputs.motion_vectors && !layout.direct_history {
            add(
                AuxiliaryMotionSource,
                extent,
                HDR_FORMAT,
                layout.scene_sample_count,
                color,
                "Xor auxiliary motion source",
                false,
            );
        }
        let resolved = color | wgpu::TextureUsages::COPY_SRC;
        if outputs.depth {
            add(
                AuxiliaryDepth,
                extent,
                wgpu::TextureFormat::R32Float,
                1,
                resolved,
                "Xor auxiliary resolved depth",
                false,
            );
        }
        if outputs.normal_roughness {
            add(
                AuxiliaryNormal,
                extent,
                HDR_FORMAT,
                1,
                resolved,
                "Xor auxiliary resolved normal",
                false,
            );
        }
        if outputs.object_id {
            add(
                AuxiliaryId,
                extent,
                wgpu::TextureFormat::R32Uint,
                1,
                resolved,
                "Xor auxiliary resolved object identity",
                false,
            );
        }
        if outputs.motion_vectors {
            add(
                AuxiliaryMotion,
                extent,
                HDR_FORMAT,
                1,
                resolved,
                "Xor auxiliary resolved motion",
                false,
            );
        }
    }
    if layout.temporal_aa {
        if !layout.direct_history {
            add(
                AuxiliaryPredictedDepthSource,
                extent,
                wgpu::TextureFormat::R32Float,
                layout.scene_sample_count,
                color,
                "Xor predicted previous depth source",
                false,
            );
        }
        add(
            AuxiliaryPredictedDepth,
            extent,
            wgpu::TextureFormat::R32Float,
            1,
            color | wgpu::TextureUsages::COPY_SRC,
            "Xor predicted previous depth resolved",
            false,
        );
    }
}

pub(in crate::canvas_wgpu::scene::targets) fn auxiliary_bytes(
    layout: FrameTargetLayout,
    outputs: CanvasAuxiliaryOutputs,
) -> Result<u64, CanvasRenderError> {
    if outputs.is_empty() {
        return Ok(0);
    }
    let sampled = 4
        + 8 * u64::from(outputs.normal_roughness)
        + 4 * u64::from(outputs.object_id)
        + 8 * u64::from(outputs.motion_vectors);
    let resolved = 4 * u64::from(outputs.depth)
        + 8 * u64::from(outputs.normal_roughness)
        + 4 * u64::from(outputs.object_id)
        + 8 * u64::from(outputs.motion_vectors);
    u64::from(layout.width)
        .checked_mul(u64::from(layout.height))
        .and_then(|p| p.checked_mul(sampled * u64::from(layout.scene_sample_count) + resolved))
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)
}
