//! 真实 V18 包与 Scene 版本门配对；新作者声明不污染默认旧包。
use super::*;
#[test]
fn e82_local_shadow_v18_preserves_original_banks_and_scene_author_fields() {
    use crate::canvas_scene::{
        CanvasLightKind, CanvasLocalShadowSettings, CanvasSceneLight, CanvasSceneSnapshot,
    };
    let (assets, options) = fixture::package();
    let old = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let mut scene = CanvasSceneSnapshot::default();
    scene
        .lights
        .push(CanvasSceneLight::new("shadow", CanvasLightKind::Point));
    let default =
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(default.metadata(), old.metadata());
    assert_eq!(default.payload(), old.payload());
    assert!(
        !serde_json::to_string(&scene)
            .unwrap()
            .contains("local_shadow")
    );
    for enabled in [false, true] {
        scene.lights[0].local_shadow = CanvasLocalShadowSettings {
            enabled,
            resolution: 256,
            priority: 7,
        };
        let encoded =
            encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
                .unwrap();
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
                .unwrap();
        assert_eq!(
            loaded.package_version,
            crate::production::RENDER_ASSET_PACKAGE_VERSION
        );
        assert_eq!(loaded.options, options);
        assert_eq!(loaded.assets.meshes.len(), assets.meshes.len());
        validate_render_scene_package_version(
            &scene,
            crate::production::RENDER_ASSET_PACKAGE_VERSION,
        )
        .unwrap();
        for old_version in [0, 1, 14, 15, 16, 17] {
            assert!(validate_render_scene_package_version(&scene, old_version).is_err());
        }
        let json = serde_json::to_vec(&scene).unwrap();
        let actual: CanvasSceneSnapshot = serde_json::from_slice(&json).unwrap();
        assert_eq!(actual.lights[0].local_shadow, scene.lights[0].local_shadow);
    }
    scene.lights[0].local_shadow.resolution = 129;
    assert!(
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .is_err()
    );
    assert!(validate_render_scene_package_version(&scene, 18).is_err());
}
