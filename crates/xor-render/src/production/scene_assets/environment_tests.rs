//! 冷HDR闭包与原数学门禁共用，不放过缺失身份，也不把关闭的引用提升为依赖。
use super::*;
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    production::{EnvironmentAssetKey, RenderEnvironmentAsset},
};
use xor_asset::{EnvironmentMetadata, EnvironmentPayload};

#[test]
fn e74_cold_environment_requires_exact_reference_and_preserves_unused_source_semantics() {
    let payload = EnvironmentPayload::from_rgba32f(
        2,
        1,
        vec![[0.25, 2.0, 1024.0, 1.0]; 2].into(),
        EnvironmentMetadata::default(),
    )
    .unwrap();
    let source = RenderEnvironmentAsset::from_payload("项目环境", "studio", 7, payload).unwrap();
    let assets = RenderAssetSnapshot {
        environments: vec![source.clone()],
        ..Default::default()
    };
    let mut scene = CanvasSceneSnapshot {
        environment: CanvasSceneEnvironment {
            mode: EnvironmentMode::HdrIbl,
            asset_key: Some(source.asset_key().clone()),
            intensity: 2.0,
            rotation_xyzw: [0.0, 1.0, 0.0, 1.0],
            ..Default::default()
        },
        ..Default::default()
    };
    validate_render_scene_assets(&scene, &assets).unwrap();
    let absent = RenderAssetSnapshot::default();
    let error = validate_render_scene_assets(&scene, &absent).unwrap_err();
    assert_eq!(error.domain, "环境引用");
    assert_eq!(error.key, "studio");
    scene.environment.asset_key.as_mut().unwrap().namespace = "另一个项目".into();
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    scene.environment.asset_key = Some(source.asset_key().clone());
    let duplicate = RenderAssetSnapshot {
        environments: vec![source.clone(), source],
        ..Default::default()
    };
    assert!(validate_render_scene_assets(&scene, &duplicate).is_err());
    scene.environment.intensity = f32::NAN;
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    scene.environment.intensity = 2.0;
    scene.environment.rotation_xyzw = [0.0; 4];
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    scene.environment.rotation_xyzw = [0.0, 0.0, 0.0, 1.0];
    scene.environment.asset_key = None;
    assert!(validate_render_scene_assets(&scene, &assets).is_err());
    scene.environment.asset_key = Some(EnvironmentAssetKey {
        namespace: "未使用的原命名空间".into(),
        key: "Assets/missing.hdr".into(),
    });
    for mode in [EnvironmentMode::Disabled, EnvironmentMode::Preview] {
        scene.environment.mode = mode;
        validate_render_scene_assets(&scene, &absent).unwrap();
    }
    scene.environment.asset_key.as_mut().unwrap().key.clear();
    assert!(validate_render_scene_assets(&scene, &absent).is_err());
}
