//! V27真实唯一HDR银行、alias/预算/旧版本拒绝；没有图保原选择性版本字节。
use super::*;
#[test]
fn ind05_lightmap_v27_bank_sharing_limits_and_legacy_bytes() {
    let (mut assets, options) = fixture::package();
    let old = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let manifest = xor_asset::LightmapManifest {
        version: 1,
        hdr_path: "external.hdr".into(),
        source_proof: xor_asset::LightmapBakeSourceProof {
            version: 1,
            digest: [19; 32],
        },
        receivers: vec![xor_asset::LightmapReceiver {
            object_id: "receiver".into(),
            uv_scale: [1.0; 2],
            uv_offset: [0.0; 2],
        }],
    };
    let source = xor_asset::LightmapPayload::from_rgba32f(
        2,
        2,
        Arc::from([[8.0, 4.0, 2.0, 1.0]; 4]),
        manifest,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let lightmap =
        RenderLightmapAsset::from_payload("bake", 29, source, Default::default()).unwrap();
    assets.lightmaps = vec![
        lightmap.clone(),
        lightmap.with_identity("alias".into(), 31).unwrap(),
    ];
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(encoded.stats().lightmap_count, 2);
    assert_eq!(encoded.stats().lightmap_bank_count, 1);
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    let a = loaded.assets.lightmap("bake").unwrap();
    let b = loaded.assets.lightmap("alias").unwrap();
    assert_eq!(a.rgba32f().as_ptr(), b.rgba32f().as_ptr());
    assert_eq!(a.rgba16f_le().as_ptr(), b.rgba16f_le().as_ptr());
    assert_eq!(a.content_id(), lightmap.content_id());
    assert_eq!(a.rgba32f()[0], [8.0, 4.0, 2.0, 1.0]);
    let low = RenderAssetPackageLimits {
        max_decoded_payload_bytes: encoded.stats().decoded_unique_payload_bytes - 1,
        ..Default::default()
    };
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), low).is_err());
    let mut forged = encoded.metadata().to_vec();
    forged[8..12].copy_from_slice(&26u32.to_le_bytes());
    assert!(decode_render_asset_package(&forged, encoded.payload(), Default::default()).is_err());
    assets.lightmaps.clear();
    let unchanged = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    assert_eq!(unchanged.metadata(), old.metadata());
    assert_eq!(unchanged.payload(), old.payload());
}

/// 尚未Ready的资产关联也属于作者语义，旧reader不能静默忽略。
#[test]
fn ind05_lightmap_scene_only_declaration_requires_v27() {
    use crate::canvas_scene::{CanvasLightmapBinding, CanvasSceneObject, CanvasSceneSnapshot};
    let (assets, options) = fixture::package();
    let scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject {
            id: "pending-receiver".into(),
            lightmap: Some(CanvasLightmapBinding {
                asset_key: "pending-lightmap".into(),
                uv_scale: [1.0; 2],
                uv_offset: [0.0; 2],
                source_proof: xor_asset::LightmapBakeSourceProof {
                    version: 1,
                    digest: [23; 32],
                },
            }),
            ..CanvasSceneObject::new(
                "pending-receiver",
                crate::canvas_scene::CanvasSceneShape::Cube,
            )
        }],
        ..Default::default()
    };
    let encoded =
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert!(validate_render_scene_package_version(&scene, 26).is_err());
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
}
