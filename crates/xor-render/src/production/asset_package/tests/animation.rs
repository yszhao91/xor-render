//! V15真实冷银行与无副本交叉门；性能/实际Compute另外验收。
use super::*;
use sha2::{Digest, Sha256};

#[test]
fn e79_animation_v15_preserves_source_keys_raw_rows_alias_and_highest_scene_version() {
    let (assets, options) = animation_fixture::package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(loaded.stats.animation_bank_count, 1);
    let expected = assets.meshes[0].animation.as_ref().unwrap();
    let actual = loaded.assets.meshes[0].animation.as_ref().unwrap();
    assert_eq!(expected.as_ref(), actual.as_ref());
    assert!(Arc::ptr_eq(
        actual,
        loaded.assets.meshes[1].animation.as_ref().unwrap()
    ));
    assert!(Arc::ptr_eq(
        &actual.source,
        loaded.assets.meshes[1].animation_source().unwrap()
    ));
    assert_eq!(
        actual
            .source
            .nodes
            .iter()
            .map(|n| n.source_index)
            .collect::<Vec<_>>(),
        [91, 4, 53]
    );
    assert_eq!(
        actual
            .source
            .clips
            .iter()
            .map(|c| c.source_index)
            .collect::<Vec<_>>(),
        [17, 31]
    );
    let again =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(encoded.metadata(), again.metadata());
    assert_eq!(encoded.payload(), again.payload());
    let mut scene = crate::canvas_scene::CanvasSceneSnapshot::default();
    let mut object = crate::canvas_scene::CanvasSceneObject::new(
        "glass",
        crate::canvas_scene::CanvasSceneShape::Cube,
    );
    object.material.inline_surface.transmission =
        Some(xor_asset::TransmissionParameters::default());
    scene.objects.push(object);
    let joint =
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(
        u32::from_le_bytes(joint.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let (legacy, legacy_options) = fixture::package();
    let old = encode_render_asset_package(&legacy, &legacy_options, Default::default()).unwrap();
    let old_loaded =
        decode_render_asset_package(old.metadata(), old.payload(), Default::default()).unwrap();
    assert_eq!(
        old_loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert!(
        old_loaded
            .assets
            .meshes
            .iter()
            .all(|m| m.animation.is_none())
    );
}

/// 重签摘要后仍须被真实语义门拒绝；完整性摘要不能代替动画几何配对。
fn resign(
    encoded: &EncodedRenderAssetPackage,
    mutate: impl FnOnce(&mut [u8], usize),
) -> (Vec<u8>, Vec<u8>) {
    let mut metadata = encoded.metadata().to_vec();
    let mut payload = encoded.payload().to_vec();
    let begin = payload.windows(8).position(|b| b == b"XORANM01").unwrap();
    // collect将原mesh animation首遇放在其vertex/index前，本手写包该bank起点为0。
    assert_eq!(begin, 0);
    let graph = u64::from_le_bytes(payload[8..16].try_into().unwrap()) as usize;
    let rows = 16 + graph + 4 + 13 + 8;
    let bank_length = rows + 3 * 48 + 4 + 1 + 24 + 13;
    let old: [u8; 32] = Sha256::digest(&payload[..bank_length]).into();
    mutate(&mut payload[..bank_length], rows);
    let new: [u8; 32] = Sha256::digest(&payload[..bank_length]).into();
    let slot = metadata.windows(32).position(|b| b == old).unwrap();
    metadata[slot..slot + 32].copy_from_slice(&new);
    metadata[24..56].copy_from_slice(&Sha256::digest(&payload));
    (metadata, payload)
}

#[test]
fn e79_animation_v15_rejects_raw_zero_weight_joint_forged_bounds_and_joint_budget() {
    let (assets, options) = animation_fixture::package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let low = RenderAssetPackageLimits {
        max_decoded_payload_bytes: encoded.stats().decoded_unique_payload_bytes - 1,
        ..Default::default()
    };
    assert!(encode_render_asset_package(&assets, &options, low).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), low).is_err());
    for mutation in [0, 1, 2, 3] {
        let (metadata, payload) = resign(&encoded, |bank, rows| match mutation {
            0 => bank[rows + 14..rows + 16].copy_from_slice(&1u16.to_le_bytes()),
            1 => bank[rows + 16..rows + 20].copy_from_slice(&f32::NAN.to_bits().to_le_bytes()),
            2 => bank[rows + 16..rows + 20].copy_from_slice(&0.5f32.to_bits().to_le_bytes()),
            _ => {
                let max_x = rows + 3 * 48 + 4 + 1 + 12;
                bank[max_x..max_x + 4].copy_from_slice(&100f32.to_bits().to_le_bytes());
            }
        });
        assert!(decode_render_asset_package(&metadata, &payload, Default::default()).is_err());
    }
    let mut invalid = assets.clone();
    let animation = Arc::make_mut(invalid.meshes[0].animation.as_mut().unwrap());
    animation.primitives[0].skin.as_mut().unwrap().joint_bounds[0]
        .as_mut()
        .unwrap()
        .max[0] = 100.;
    assert!(encode_render_asset_package(&invalid, &options, Default::default()).is_err());
    let names = RenderAssetPackageLimits {
        max_string_bytes: 4,
        ..Default::default()
    };
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), names).is_err());
}
