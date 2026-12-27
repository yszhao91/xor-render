//! 每真实附件一条请求；关闭Bloom的不可写零bank禁止混入普通颜色复用。
use super::{AttachmentKey, FrameTargetLayout, DEPTH_FORMAT, HDR_FORMAT, PERCEPTUAL_FORMAT};
mod auxiliary;
mod reactive;
mod screen_ao;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum AttachmentRole {
    Hdr,
    ScenePostHdr,
    /// 同批作者附件序号，仅定位同一原池请求。
    Author(u16),
    /// 作者图形同批真实深度附件；仍由原AttachmentPool计费/事务。
    AuthorDepth(u16),
    Depth,
    BloomA,
    BloomB,
    Perceptual,
    HdrMsaa,
    AuxiliaryDepthSource,
    AuxiliaryNormalSource,
    AuxiliaryIdSource,
    AuxiliaryMotionSource,
    AuxiliaryPredictedDepthSource,
    SurfaceMemo(u8),
    WindVisibility,
    AuxiliaryDepth,
    AuxiliaryNormal,
    AuxiliaryId,
    AuxiliaryMotion,
    AuxiliaryPredictedDepth,
    ReactiveSource,
    Reactive,
    ScreenAoRaw,
    ScreenAoFiltered,
}
#[derive(Debug, Clone)]
pub(in crate::canvas_wgpu) struct AttachmentRequest {
    pub role: AttachmentRole,
    pub key: AttachmentKey,
    pub label: &'static str,
    pub immutable_zero: bool,
}

pub(super) fn requests(layout: FrameTargetLayout) -> Vec<AttachmentRequest> {
    use AttachmentRole::*;
    let extent = [layout.width, layout.height];
    let color = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let mut out = Vec::with_capacity(layout.resource_count() as usize);
    let mut add = |role, size, format, samples, usage, label, zero| {
        out.push(AttachmentRequest {
            role,
            key: AttachmentKey::d2(size, format, samples, usage),
            label,
            immutable_zero: zero,
        })
    };
    add(
        Hdr,
        extent,
        HDR_FORMAT,
        1,
        color | wgpu::TextureUsages::COPY_SRC,
        "Xor production HDR scene",
        false,
    );
    add(
        Depth,
        extent,
        DEPTH_FORMAT,
        layout.scene_sample_count,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        "Xor production scene depth",
        false,
    );
    add(
        BloomA,
        if layout.bloom_enabled { extent } else { [1, 1] },
        HDR_FORMAT,
        1,
        color,
        "Xor production bloom ping / immutable zero",
        !layout.bloom_enabled,
    );
    if layout.bloom_enabled {
        add(
            BloomB,
            extent,
            HDR_FORMAT,
            1,
            color,
            "Xor production bloom pong",
            false,
        );
    }
    if layout.spatial_aa_bytes != 0 {
        add(
            Perceptual,
            extent,
            PERCEPTUAL_FORMAT,
            1,
            color,
            "Xor production perceptual spatial AA input",
            false,
        );
    }
    if layout.msaa_color_bytes != 0 {
        add(
            HdrMsaa,
            extent,
            HDR_FORMAT,
            layout.scene_sample_count,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            "Xor production multisampled HDR scene",
            false,
        );
    }
    auxiliary::append(layout, &mut out);
    reactive::append(layout, &mut out);
    screen_ao::append(layout, &mut out);
    out
}

pub(super) use auxiliary::auxiliary_bytes;
pub(super) use reactive::temporal_bytes;
