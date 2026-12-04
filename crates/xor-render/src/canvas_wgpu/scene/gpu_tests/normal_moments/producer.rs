//! 同一真实Importer生成作者mip和统计侧载，不用测试手造统计冒充冷产线。
use super::*;
use std::{
    io::Write,
    sync::atomic::{AtomicU64, Ordering},
};
use xor_asset::{
    TextureImportSettings, TextureImporter, TextureMipRecipe, TextureNormalStatistics,
    TextureNormalY, TexturePayload,
};
static NEXT: AtomicU64 = AtomicU64::new(1);

pub(in crate::canvas_wgpu::scene::gpu_tests) fn cook(constant: bool) -> TexturePayload {
    let mut rgba = Vec::with_capacity(128 * 128 * 4);
    for y in 0..128 {
        for x in 0..128 {
            rgba.extend(if constant {
                [112, 143, 251, 255]
            } else {
                [
                    if x % 2 == 0 { 112 } else { 143 },
                    if y % 2 == 0 { 112 } else { 143 },
                    251,
                    255,
                ]
            });
        }
    }
    let mut encoded = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut encoded, 128, 128);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&rgba)
            .unwrap();
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("xor-e72-source-{}-{id}.png", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.write_all(&encoded).unwrap();
    drop(file);
    let payload = TextureImporter::new().load_payload(
        &path,
        &TextureImportSettings {
            srgb: false,
            mip_recipe: TextureMipRecipe::TangentNormal {
                source_y: TextureNormalY::Positive,
            },
            normal_statistics: TextureNormalStatistics::MomentsV1,
            ..Default::default()
        },
    );
    std::fs::remove_file(&path).unwrap();
    let payload = payload.unwrap();
    let label = if constant {
        "e72-constant-author"
    } else {
        "e72-four-directions-author"
    };
    super::super::image::save(label, "png", &encoded);
    super::super::image::save(label, "cook", &payload.encode().unwrap());
    let chain = payload.normal_statistics.as_ref().unwrap();
    assert_eq!(chain.mips.len(), payload.mips.len());
    assert_eq!(chain.mips[0].width, 128);
    assert_eq!(chain.provenance.flags.constant_direction(), constant);
    assert!(chain.provenance.flags.whole_source_positive_z());
    if !constant {
        // 手写黄金：四个对称方向的面积均值为+Z，作者RGB mip仍独立归一并量化。
        for mip in &payload.mips[1..] {
            assert!(mip
                .rgba8
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [128, 128, 255, 255]));
        }
    }
    payload
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn texture(
    payload: &TexturePayload,
) -> RenderTextureAsset {
    RenderTextureAsset {
        key: "normal-statistics-source".into(),
        revision: 1,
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
    }
}
