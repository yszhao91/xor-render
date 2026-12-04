//! 新扩展与既有涂层/HDR联合冷包，不靠孤立字段证明生产能力。
use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use xor_asset::{
    MaterialSpecularTextures, SpecularParameterOverrides, SpecularParameters,
    SpecularTextureCoordinates, SpecularTextureSamplers, TextureUvTransform,
};

fn package() -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let (mut assets, options) = clearcoat::package();
    assets.materials[0].surface.specular = Some(SpecularParameters {
        factor: f32::from_bits(1),
        color: [-0.0, 2.0, f32::MAX],
    });
    assets.materials[0].surface.ior = Some(0.0);
    assets.materials[0].textures.specular = Some(MaterialSpecularTextures {
        factor: Some("linear".into()),
        color: Some("t".into()),
        samplers: SpecularTextureSamplers::from_slots([
            Some(TextureSamplerDescriptor::default()),
            None,
        ]),
        coordinates: SpecularTextureCoordinates::from_slots([
            Some(TextureUvTransform {
                tex_coord: 1,
                offset: [-0.0, 0.25],
                rotation: 0.7,
                scale: [-2.0, 0.0],
            }),
            None,
        ]),
    });
    assets.material_instances[0].overrides.specular = Some(SpecularParameterOverrides {
        factor: Some(-0.0),
        color: None,
    });
    assets.material_instances[0].overrides.ior = Some(2.42);
    (assets, options)
}

#[test]
fn e77_specular_v13_keeps_bits_inheritance_two_slots_and_original_shared_banks() {
    let (assets, options) = package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(loaded.options, options);
    let original = assets.materials[0].surface.specular.unwrap();
    let actual = loaded.assets.materials[0].surface.specular.unwrap();
    assert_eq!(actual.factor.to_bits(), original.factor.to_bits());
    assert_eq!(
        actual.color.map(f32::to_bits),
        original.color.map(f32::to_bits)
    );
    assert_eq!(
        loaded.assets.materials[0].surface.ior.unwrap().to_bits(),
        0.0f32.to_bits()
    );
    assert_eq!(
        loaded.assets.materials[0].textures,
        assets.materials[0].textures
    );
    let library = CompiledMaterialLibrary::compile(&loaded.assets);
    assert!(library.issues().is_empty());
    let resolved = library.get("i").unwrap();
    assert_eq!(
        resolved.surface.specular.unwrap().factor.to_bits(),
        (-0.0f32).to_bits()
    );
    assert_eq!(
        resolved.surface.specular.unwrap().color.map(f32::to_bits),
        original.color.map(f32::to_bits)
    );
    assert_eq!(resolved.surface.ior, Some(2.42));
    assert_eq!(
        resolved.textures.specular,
        assets.materials[0].textures.specular
    );
    assert!(resolved.surface.clearcoat.is_some());
    assert_eq!(loaded.stats.environment_bank_count, 1);
    assert_eq!(
        loaded.assets.environments[0].rgba32f().as_ptr(),
        loaded.assets.environments[1].rgba32f().as_ptr()
    );
    assert_eq!(
        loaded.assets.textures[0].mips[0].rgba8.as_ptr(),
        loaded.assets.textures[1].mips[0].rgba8.as_ptr()
    );
    let encoded_again =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(encoded.metadata(), encoded_again.metadata());
    assert_eq!(encoded.payload(), encoded_again.payload());
}

#[test]
fn e77_specular_v13_strict_limits_and_scene_assets_choose_joint_highest_version() {
    let (assets, options) = package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let low = RenderAssetPackageLimits {
        max_resolved_texture_name_bytes: encoded.stats().resolved_texture_name_bytes - 1,
        ..Default::default()
    };
    assert!(encode_render_asset_package(&assets, &options, low).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), low).is_err());
    for invalid in [f32::NAN, f32::INFINITY, -0.1, 0.5] {
        let mut bad = assets.clone();
        bad.materials[0].surface.ior = Some(invalid);
        assert!(encode_render_asset_package(&bad, &options, Default::default()).is_err());
    }
    let mut bad = assets.clone();
    bad.material_instances[0].overrides.unlit = Some(true);
    assert!(encode_render_asset_package(&bad, &options, Default::default()).is_err());
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("primitive", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    // Scene要求V12时不能把资产自身所需V13降回12。
    scene.objects[0].material.use_inline = true;
    let joint =
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(
        u32::from_le_bytes(joint.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    scene.objects[0].material.inline_surface.ior = Some(1.5);
    for version in [0, 1, 11, 12] {
        assert!(validate_render_scene_package_version(&scene, version).is_err());
    }
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
    let empty = RenderAssetSnapshot::default();
    let inline =
        encode_render_asset_package_for_scene(&empty, &options, &scene, Default::default())
            .unwrap();
    let loaded =
        decode_render_asset_package(inline.metadata(), inline.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    // 没有新声明时既有V12目录和完整载荷保持选择，不无条件升级。
    let (legacy, legacy_options) = clearcoat::package();
    let old = encode_render_asset_package(&legacy, &legacy_options, Default::default()).unwrap();
    assert_eq!(
        u32::from_le_bytes(old.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let old_loaded =
        decode_render_asset_package(old.metadata(), old.payload(), Default::default()).unwrap();
    assert_eq!(old_loaded.assets.materials[0].surface.specular, None);
    assert_eq!(old_loaded.assets.materials[0].surface.ior, None);
    assert_eq!(old_loaded.assets.materials[0].textures.specular, None);
}
