//! V31完整规范来源与旧Reader选择；None不改变原V29/V30字节协议。
use super::*;
fn source() -> RenderAssetSnapshot {
    let payload = Arc::new(
        xor_asset::TerrainControlPayload::from_rgba(
            2,
            2,
            vec![64, 0, 0, 64, 0, 128, 0, 128, 0, 0, 255, 255, 0, 0, 0, 0].into(),
            Default::default(),
        )
        .unwrap(),
    );
    RenderAssetSnapshot {
        terrain_controls: vec![
            RenderTerrainControlAsset::from_payload("control-a".into(), 7, payload.clone())
                .unwrap(),
            RenderTerrainControlAsset::from_payload("control-b".into(), 9, payload).unwrap(),
        ],
        ..Default::default()
    }
}
#[test]
fn terrain_control_package_v31_preserves_complete_source_and_owner_aliases() {
    let assets = source();
    let limits = RenderAssetPackageLimits::default();
    let encoded =
        encode_render_asset_package(&assets, &RuntimeRenderOptions::default(), limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(loaded.stats.terrain_control_count, 2);
    assert_eq!(loaded.stats.terrain_control_bank_count, 1);
    assert_eq!(loaded.stats, encoded.stats());
    assert!(Arc::ptr_eq(
        loaded.assets.terrain_controls[0].source(),
        loaded.assets.terrain_controls[1].source()
    ));
    for (before, after) in assets
        .terrain_controls
        .iter()
        .zip(&loaded.assets.terrain_controls)
    {
        assert_eq!(before.key(), after.key());
        assert_eq!(before.revision(), after.revision());
        assert_eq!(before.source().rgba(), after.source().rgba());
        assert_eq!(
            before.source().source_digest(),
            after.source().source_digest()
        );
    }
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
    let mut truncated = encoded.payload().to_vec();
    truncated.pop();
    assert!(decode_render_asset_package(encoded.metadata(), &truncated, limits).is_err());
    let mut corrupt = encoded.payload().to_vec();
    corrupt[49] ^= 1;
    assert!(decode_render_asset_package(encoded.metadata(), &corrupt, limits).is_err());
}
#[test]
fn terrain_control_package_joint_peak_is_finite_and_scene_version_is_explicit() {
    let assets = source();
    let limits = RenderAssetPackageLimits::default();
    let encoded =
        encode_render_asset_package(&assets, &RuntimeRenderOptions::default(), limits).unwrap();
    let bytes = assets.terrain_controls[0].source().logical_bytes();
    let peak = encoded.stats().decoded_unique_payload_bytes
        + encoded.stats().payload_bytes
        + encoded.metadata.capacity() as u64
        + bytes
        + 48;
    assert!(
        encode_render_asset_package(
            &assets,
            &RuntimeRenderOptions::default(),
            RenderAssetPackageLimits {
                max_decoded_payload_bytes: peak - 1,
                ..limits
            }
        )
        .is_err()
    );
    assert_eq!(limits.max_decoded_payload_bytes, 1 << 30);
    let mut scene = crate::canvas_scene::CanvasSceneSnapshot::default();
    let mut object = crate::canvas_scene::CanvasSceneObject::new(
        "t",
        crate::canvas_scene::CanvasSceneShape::Plane,
    );
    object.mesh_asset = Some("terrain:t".into());
    scene.objects.push(object);
    scene
        .terrain_bindings
        .push(crate::canvas_scene::CanvasTerrainBinding {
            object_id: "t".into(),
            heightfield: None,
            control_map: Some("control-a".into()),
            size: [8., 1., 8.],
            resolution: [9, 9],
            settings: TerrainGridSettings {
                chunk_cells: 8,
                ..Default::default()
            },
        });
    assert!(validate_render_scene_package_version(&scene, 30).is_err());
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
    scene.terrain_bindings[0].control_map = None;
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
    let json = serde_json::to_value(&scene.terrain_bindings[0]).unwrap();
    assert!(json.get("control_map").is_none());
}
