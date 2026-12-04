//! 常驻费用合同的作者来源与独立完整修订夹具。
use super::Revision;
use crate::production::{RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip};
use std::collections::HashMap;

pub(super) fn limits() -> wgpu::Limits {
    wgpu::Limits {
        max_texture_dimension_2d: 4096,
        max_buffer_size: 16 << 20,
        ..Default::default()
    }
}

pub(super) fn image(key: &str) -> RenderTextureAsset {
    image_extent(key, [37, 19])
}

pub(super) fn image_extent(key: &str, extent: [u32; 2]) -> RenderTextureAsset {
    let [mut w, mut h] = extent;
    let mut mips = Vec::new();
    loop {
        mips.push(RenderTextureMip {
            width: w,
            height: h,
            rgba8: vec![0; (w * h * 4) as usize].into(),
        });
        if w == 1 && h == 1 {
            break;
        }
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb: true,
        mips,
        cooked_bc7: None,
        mip_provenance: None,
    }
}

pub(super) fn assets() -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        textures: vec![image("paint")],
        ..Default::default()
    }
}

pub(super) fn full_revision(
    value: u64,
    srgb: bool,
    extent: [u32; 2],
    mip_count: usize,
) -> Revision {
    Revision {
        value,
        srgb,
        mip_provenance: None,
        format: if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        },
        derived_payload_digest: None,
        extent,
        mip_count,
        source_extent: extent,
        source_mip_count: mip_count,
        first_source_mip: 0,
        sampling_scale: [1.0; 2],
    }
}

pub(super) fn cached() -> HashMap<&'static str, Revision> {
    HashMap::from([("paint", full_revision(1, true, [37, 19], 6))])
}
