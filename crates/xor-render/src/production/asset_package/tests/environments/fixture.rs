//! 真实HDR/PNG Importer与程序化非half源；不伪造受信载荷或摘要。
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
            "xor-e74-package-{}-{}",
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
    let temp = TempSource::new();
    let path = temp.0.join("source.hdr");
    std::fs::write(
        &path,
        include_bytes!("../../../environment_assets/tests/fixtures/e38-tiny-nonexact.hdr"),
    )
    .unwrap();
    let payload = xor_asset::EnvironmentImporter::load_payload(
        &path,
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    let original =
        RenderEnvironmentAsset::from_payload("world", "hdr", 73, payload.clone()).unwrap();
    let alias = original.with_identity("world", "alias", 79).unwrap();
    let independent = RenderEnvironmentAsset::from_payload("another", "hdr", 83, payload).unwrap();
    let procedural = RenderEnvironmentAsset::from_payload(
        "world",
        "bits",
        97,
        xor_asset::EnvironmentPayload::from_rgba32f(
            2,
            1,
            Arc::from([
                [
                    -0.0,
                    f32::from_bits(1),
                    f32::from_bits(0.3f32.to_bits() + 1),
                    1.0,
                ],
                [65504.0, 1.0 / 3.0, 1e-12, 1.0],
            ]),
            Default::default(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(original.rgba32f().as_ptr(), alias.rgba32f().as_ptr());
    assert_eq!(original.rgba16f_le().as_ptr(), alias.rgba16f_le().as_ptr());
    assert_ne!(
        original.rgba16f_le().as_ptr(),
        independent.rgba16f_le().as_ptr()
    );
    let (mut assets, options) = super::super::fixture::package();
    assets.environments = vec![original, alias, independent, procedural];
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[240, 32, 224, 255, 16, 220, 160, 255])
            .unwrap();
    }
    let path = temp.0.join("normal.png");
    std::fs::write(&path, png).unwrap();
    let imported = xor_asset::TextureImporter::new()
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
        key: "normal-env".into(),
        revision: 37,
        srgb: imported.srgb,
        mip_provenance: imported.mip_provenance,
        cooked_bc7: imported.cooked_bc7.clone(),
        mips: imported
            .mips
            .iter()
            .map(|m| RenderTextureMip {
                width: m.width,
                height: m.height,
                rgba8: m.rgba8.clone(),
            })
            .collect(),
    };
    assets.normal_statistics.push(
        RenderNormalMomentAsset::from_payload(&texture, &imported)
            .unwrap()
            .unwrap(),
    );
    assets.textures.push(texture);
    let uv: Arc<[[f32; 2]]> = assets.meshes[0]
        .vertices
        .iter()
        .map(|v| v.uv)
        .collect::<Vec<_>>()
        .into();
    for mesh in &mut assets.meshes {
        mesh.uv1 = Some(uv.clone());
        for slot in &mut mesh.submeshes {
            slot.uv1_available = true;
        }
    }
    assets.materials[0].textures.normal = Some("normal-env".into());
    assets.materials[0].surface.normal_scale = -2.0;
    assets.materials[0].textures.coordinates.normal = Some(TextureUvTransform {
        tex_coord: 1,
        offset: [-0.0, 0.25],
        scale: [-2.0, 3.0],
        rotation: 0.5,
    });
    assets.materials[0].textures.samplers.normal =
        Some(TextureSamplerDescriptor::from_codes([1, 2, 0, 4]).unwrap());
    let mut bc = super::super::bc7::fixture::texture();
    bc.key = "env-bc".into();
    assets.textures.push(bc);
    (assets, options)
}
pub(super) fn version(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[8..12].try_into().unwrap())
}
pub(super) fn record(metadata: &[u8], kind: u8) -> (usize, std::ops::Range<usize>) {
    let count = u32::from_le_bytes(metadata[56..60].try_into().unwrap()) as usize;
    (0..count)
        .find_map(|id| {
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
pub(super) fn directory_start(metadata: &[u8], assets: &RenderAssetSnapshot) -> usize {
    metadata.len()
        - 12
        - 4
        - assets
            .environments
            .iter()
            .map(|s| 52 + s.namespace().len() + s.key().len())
            .sum::<usize>()
}
