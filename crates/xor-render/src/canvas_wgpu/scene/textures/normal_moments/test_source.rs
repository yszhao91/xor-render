//! 真TextureImporter从PNG构建作者mip与原源矩；测试不另造统计算法/摘要。
use crate::production::{
    RenderAssetSnapshot, RenderNormalMomentAsset, RenderTextureAsset, RenderTextureMip,
};
use std::{
    fs::File,
    sync::atomic::{AtomicU64, Ordering},
};
static SERIAL: AtomicU64 = AtomicU64::new(0);
pub(in crate::canvas_wgpu::scene) fn assets(revision: u64) -> RenderAssetSnapshot {
    let path = std::env::temp_dir().join(format!(
        "xor-normal-moment-{}-{}.png",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let mut rgba = Vec::new();
    for y in 0..4 {
        for x in 0..4 {
            let nx = if revision.is_multiple_of(2) {
                180
            } else {
                if (x + y) % 2 == 0 { 80 } else { 170 }
            };
            rgba.extend([nx, 128, 230, 255]);
        }
    }
    {
        let mut encoder = png::Encoder::new(File::create(&path).unwrap(), 4, 4);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&rgba).unwrap();
        writer.finish().unwrap();
    }
    let settings = xor_asset::TextureImportSettings {
        srgb: false,
        max_size: 0,
        mip_recipe: xor_asset::TextureMipRecipe::TangentNormal {
            source_y: xor_asset::TextureNormalY::Positive,
        },
        normal_statistics: xor_asset::TextureNormalStatistics::MomentsV1,
        ..Default::default()
    };
    let payload = xor_asset::TextureImporter::new()
        .load_payload(&path, &settings)
        .unwrap();
    std::fs::remove_file(&path).unwrap();
    let texture = RenderTextureAsset {
        key: "revision-image".into(),
        revision,
        srgb: payload.srgb,
        mip_provenance: payload.mip_provenance,
        cooked_bc7: payload.cooked_bc7.clone(),
        mips: payload
            .mips
            .iter()
            .map(|m| RenderTextureMip {
                width: m.width,
                height: m.height,
                rgba8: m.rgba8.clone(),
            })
            .collect(),
    };
    let statistics = RenderNormalMomentAsset::from_payload(&texture, &payload)
        .unwrap()
        .unwrap();
    RenderAssetSnapshot {
        textures: vec![texture],
        normal_statistics: vec![statistics],
        ..Default::default()
    }
}
