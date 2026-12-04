//! 解析源使用正规验证 payload；文件源严格走 Radiance Importer 的生产入口。
use super::*;
use crate::canvas_scene::{CanvasSceneEnvironment, EnvironmentMode};
use crate::production::{RenderAssetSnapshot, RenderEnvironmentAsset};
use std::sync::Arc;
use xor_asset::importers::environment::{
    EnvironmentImportContext, EnvironmentImportSettings, EnvironmentImporter, EnvironmentMetadata,
    EnvironmentPayload,
};

#[derive(Clone, Copy)]
pub(super) enum Field {
    Constant([f64; 3]),
    Direction,
    Gaussian { direction: [f64; 3], sigma: f64 },
}

impl Field {
    pub fn sample(self, n: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Constant(rgb) => rgb,
            Self::Direction => n.map(|n| 0.5 + 0.25 * n),
            Self::Gaussian { direction, sigma } => {
                let theta = oracle::dot(n, direction).clamp(-1.0, 1.0).acos();
                [1024.0 * (-0.5 * (theta / sigma).powi(2)).exp(); 3]
            }
        }
    }
}

pub(super) fn analytic(width: u32, field: Field, revision: u64) -> RenderEnvironmentAsset {
    let height = width / 2;
    let pixels: Arc<[[f32; 4]]> = (0..height)
        .flat_map(|y| {
            (0..width).map(move |x| {
                let n = oracle::panorama_direction(
                    (f64::from(x) + 0.5) / f64::from(width),
                    (f64::from(y) + 0.5) / f64::from(height),
                );
                let rgb = field.sample(n);
                [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32, 1.0]
            })
        })
        .collect::<Vec<_>>()
        .into();
    from_pixels(width, pixels, revision)
}

pub(super) fn from_pixels(
    width: u32,
    pixels: Arc<[[f32; 4]]>,
    revision: u64,
) -> RenderEnvironmentAsset {
    let payload =
        EnvironmentPayload::from_rgba32f(width, width / 2, pixels, EnvironmentMetadata::default())
            .unwrap();
    RenderEnvironmentAsset::from_payload("e36-fixture", "lighting", revision, payload).unwrap()
}

pub(super) fn hdr_file() -> RenderEnvironmentAsset {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../xor-asset/tests/fixtures/environment/radiance-values.hdr");
    let source = std::fs::read(&path).unwrap();
    super::super::image::save("e36-formal-radiance-source", "hdr", &source);
    let payload = EnvironmentImporter::load_payload(
        &path,
        &EnvironmentImportSettings::default(),
        &EnvironmentImportContext::default(),
    )
    .unwrap();
    RenderEnvironmentAsset::from_payload("e36-file", "radiance-values", 1, payload).unwrap()
}

pub(super) fn scene(asset: &RenderEnvironmentAsset) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::hdr_numerics::fixture();
    scene.lights.clear();
    let object = &mut scene.objects[0];
    object.material.inline_surface.base_color = [0.6, 0.4, 0.2, 1.0];
    object.material.inline_surface.metallic = 0.0;
    object.material.inline_surface.roughness = 0.5;
    object.material.inline_surface.emissive_color = [0.0; 3];
    object.material.inline_surface.emissive_strength = 0.0;
    object.material.inline_textures.normal = None;
    scene.environment = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(asset.asset_key().clone()),
        ..Default::default()
    };
    assets.environments = vec![asset.clone()];
    (scene, assets)
}
