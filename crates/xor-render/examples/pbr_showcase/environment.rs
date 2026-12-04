//! 真实HDR导入；只设置公开环境参数，保留源辐射值。
use super::arguments::Arguments;
use serde_json::{json, Value};
use std::time::Instant;
use xor_asset::{EnvironmentImportContext, EnvironmentImportSettings, EnvironmentImporter};
use xor_render::{
    canvas_scene::{CanvasSceneEnvironment, CanvasSceneSnapshot, EnvironmentMode},
    production::{RenderAssetSnapshot, RenderEnvironmentAsset},
};

pub(super) fn apply(
    args: &Arguments,
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
) -> Result<Value, String> {
    let started = Instant::now();
    let path = args.environment.canonicalize().map_err(|e| e.to_string())?;
    let payload = EnvironmentImporter::load_payload(
        &path,
        &EnvironmentImportSettings::default(),
        &EnvironmentImportContext::default(),
    )
    .map_err(|e| e.to_string())?;
    let asset = RenderEnvironmentAsset::from_payload("pbr-showcase", "studio", 1, payload)
        .map_err(|e| e.to_string())?;
    let half_angle = args.environment_rotation_degrees.to_radians() * 0.5;
    scene.environment = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(asset.asset_key().clone()),
        rotation_xyzw: [0.0, half_angle.sin(), 0.0, half_angle.cos()],
        ..Default::default()
    };
    let report = json!({
        "path": path, "source_size": [asset.width(),asset.height()],
        "radiance_policy": "PreserveEncodedRadiance", "intensity": 1.0,
        "rotation_degrees": args.environment_rotation_degrees,
        "import_prepare_cpu_ms": started.elapsed().as_secs_f64()*1000.0,
        "source": "https://polyhaven.com/a/studio_small_09", "license": "CC0"
    });
    assets.environments.push(asset);
    Ok(report)
}
