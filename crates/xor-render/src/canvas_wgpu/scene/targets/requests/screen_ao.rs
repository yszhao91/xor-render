//! 两张实际R8附件与原池同descriptor复用；不把默认白fallback当AO执行。
use super::{AttachmentRequest, AttachmentRole};
use crate::canvas_wgpu::scene::targets::{AttachmentKey, FrameTargetLayout};
pub(super) fn append(layout: FrameTargetLayout, out: &mut Vec<AttachmentRequest>) {
    if !layout.screen_ao {
        return;
    }
    for (role, label) in [
        (AttachmentRole::ScreenAoRaw, "Xor SSAO raw visibility"),
        (
            AttachmentRole::ScreenAoFiltered,
            "Xor SSAO bilateral visibility",
        ),
    ] {
        out.push(AttachmentRequest {
            role,
            key: AttachmentKey::d2(
                [layout.width, layout.height],
                wgpu::TextureFormat::R8Unorm,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | if role == AttachmentRole::ScreenAoFiltered
                        && crate::canvas_wgpu::scene::split_light::kernel::selected().tile
                    {
                        wgpu::TextureUsages::COPY_DST
                    } else {
                        wgpu::TextureUsages::empty()
                    },
            ),
            label,
            immutable_zero: false,
        });
    }
}
