//! 新族作者presence、共享动态bank和联合版本门；旧载荷保持原字节选择。
use super::*;
use xor_asset::{
    AnisotropyParameters, MaterialAnisotropyTextures, MaterialSheenTextures, SheenParameters,
};

#[test]
fn e80_surface_v16_real_banks_author_presence_and_scene_version_are_strict() {
    let (mut assets, options) = animation_fixture::package();
    assets.materials[0].surface.unlit = false;
    assets.materials[0].surface.anisotropy = Some(AnisotropyParameters {
        strength: 0.,
        rotation: -12.34567,
    });
    assets.materials[0].surface.sheen = Some(SheenParameters {
        color: [0.125, 0., 1.],
        roughness: 0.,
    });
    assets.materials[0].textures.anisotropy = Some(MaterialAnisotropyTextures::default());
    assets.materials[0].textures.sheen = Some(MaterialSheenTextures::default());
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(loaded.assets.materials[0], assets.materials[0]);
    assert_eq!(loaded.stats.animation_bank_count, 1);
    assert!(Arc::ptr_eq(
        loaded.assets.meshes[0].animation.as_ref().unwrap(),
        loaded.assets.meshes[1].animation.as_ref().unwrap()
    ));
    let again =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(encoded.metadata(), again.metadata());
    assert_eq!(encoded.payload(), again.payload());
    let strict = RenderAssetPackageLimits {
        max_decoded_payload_bytes: loaded.stats.decoded_unique_payload_bytes - 1,
        ..Default::default()
    };
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), strict).is_err());
    let marker = (-12.34567_f32).to_le_bytes();
    let offsets = encoded
        .metadata()
        .windows(4)
        .enumerate()
        .filter_map(|(i, v)| (v == marker).then_some(i))
        .collect::<Vec<_>>();
    assert_eq!(offsets.len(), 1, "独立旋转位序黄金应只出现一次");
    let mut forged = encoded.metadata().to_vec();
    forged[offsets[0]..offsets[0] + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(
        decode_render_asset_package(&forged, encoded.payload(), Default::default()).is_err(),
        "typed元数据语义校验不能只依赖外清单摘要"
    );
    let mut truncated = encoded.metadata().to_vec();
    truncated.pop();
    assert!(
        decode_render_asset_package(&truncated, encoded.payload(), Default::default()).is_err()
    );
    let mut scene = crate::canvas_scene::CanvasSceneSnapshot::default();
    let mut object = crate::canvas_scene::CanvasSceneObject::new(
        "surface",
        crate::canvas_scene::CanvasSceneShape::Cube,
    );
    object.material.inline_surface.anisotropy = Some(AnisotropyParameters::default());
    scene.objects.push(object);
    let empty = RenderAssetSnapshot::default();
    let inline =
        encode_render_asset_package_for_scene(&empty, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(
        u32::from_le_bytes(inline.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert!(validate_render_scene_package_version(&scene, 15).is_err());
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
    let (old, old_options) = fixture::package();
    let old = encode_render_asset_package(&old, &old_options, Default::default()).unwrap();
    let decoded =
        decode_render_asset_package(old.metadata(), old.payload(), Default::default()).unwrap();
    assert_eq!(
        decoded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert!(
        decoded
            .assets
            .materials
            .iter()
            .all(|m| m.surface.anisotropy.is_none() && m.surface.sheen.is_none())
    );
    let old_again =
        encode_render_asset_package(&decoded.assets, &decoded.options, Default::default()).unwrap();
    assert_eq!(old.metadata(), old_again.metadata());
    assert_eq!(old.payload(), old_again.payload());
}
