//! 手写PNG源经真实Importer；同chain alias与独立chain分开，不伪造provenance。
use super::*;
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
struct TempSource(PathBuf);
impl TempSource {
    fn new() -> Self {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "xor-e72-moments-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for TempSource {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
pub(super) fn package() -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let source = TempSource::new();
    let path = source.0.join("normal.png");
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 5, 3);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels = (0..15)
            .flat_map(|i| {
                if i % 2 == 0 {
                    [240, 32, 224, 255]
                } else {
                    [16, 220, 160, 255]
                }
            })
            .collect::<Vec<_>>();
        writer.write_image_data(&pixels).unwrap();
    }
    std::fs::write(&path, png).unwrap();
    let payload = xor_asset::TextureImporter::new()
        .load_payload(
            &path,
            &xor_asset::TextureImportSettings {
                srgb: false,
                mip_recipe: xor_asset::TextureMipRecipe::TangentNormal {
                    source_y: xor_asset::TextureNormalY::Positive,
                },
                normal_statistics: xor_asset::TextureNormalStatistics::MomentsV1,
                ..Default::default()
            },
        )
        .unwrap();
    let texture = RenderTextureAsset {
        key: "normal-a".into(),
        revision: 37,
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
    let pair = RenderNormalMomentAsset::from_payload(&texture, &payload)
        .unwrap()
        .unwrap();
    let mut alias = texture.clone();
    alias.key = "normal-b".into();
    let mut alias_pair = pair.clone();
    alias_pair.texture_key = alias.key.clone();
    let mut independent = texture.clone();
    independent.key = "normal-c".into();
    let independent_pair = RenderNormalMomentAsset {
        texture_key: independent.key.clone(),
        texture_revision: independent.revision,
        chain: Arc::new((*pair.chain).clone()),
    };
    (
        RenderAssetSnapshot {
            textures: vec![texture, alias, independent],
            normal_statistics: vec![pair, alias_pair, independent_pair],
            ..Default::default()
        },
        RuntimeRenderOptions::default(),
    )
}
pub(super) fn version(metadata: &[u8]) -> u32 {
    u32::from_le_bytes(metadata[8..12].try_into().unwrap())
}
pub(super) fn record(metadata: &[u8], kind: u8) -> (usize, std::ops::Range<usize>) {
    let n = u32::from_le_bytes(metadata[56..60].try_into().unwrap()) as usize;
    (0..n)
        .find_map(|id| {
            // 80B头+244B当前完整配置；bank固定57B不借Rust内存布局。
            let start = 324 + id * 57;
            if metadata[start] != kind {
                return None;
            }
            let offset =
                u64::from_le_bytes(metadata[start + 9..start + 17].try_into().unwrap()) as usize;
            let length =
                u64::from_le_bytes(metadata[start + 17..start + 25].try_into().unwrap()) as usize;
            Some((start, offset..offset + length))
        })
        .unwrap()
}
pub(super) fn refresh(
    metadata: &mut [u8],
    payload: &[u8],
    record: usize,
    range: std::ops::Range<usize>,
) {
    metadata[24..56].copy_from_slice(&Sha256::digest(payload));
    metadata[record + 25..record + 57].copy_from_slice(&Sha256::digest(&payload[range]));
}
pub(super) fn directory_start(metadata: &[u8]) -> usize {
    // 三个等长8B key，末目录u32 count+[u32 len+key+u64 revision+u32 bank]×3。
    let start = metadata.len() - 16 - 4 - 24 * 3;
    assert_eq!(
        u32::from_le_bytes(metadata[start..start + 4].try_into().unwrap()),
        3
    );
    start
}
