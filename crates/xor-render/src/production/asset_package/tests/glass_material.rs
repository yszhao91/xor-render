//! 新光学层、原节点尺度和既有HDR/涂层共享bank的联合冷包合同。
use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use xor_asset::{
    MaterialTransmissionTextures, MaterialVolumeTextures, ModelVolumeTransform, SpecularParameters,
    TransmissionParameters, VolumeAttenuationDistance, VolumeParameterOverrides, VolumeParameters,
};

fn package() -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let (mut assets, options) = clearcoat::package();
    let material = &mut assets.materials[0];
    material.surface.specular = Some(SpecularParameters::default());
    material.surface.ior = Some(1.5);
    material.surface.transmission = Some(TransmissionParameters { factor: 0.75 });
    material.surface.volume = Some(VolumeParameters {
        thickness: f32::from_bits(1),
        attenuation_distance: VolumeAttenuationDistance::Finite(0.75),
        attenuation_color: [-0.0, 0.5, 1.0],
    });
    material.textures.transmission = Some(MaterialTransmissionTextures {
        factor: Some("linear".into()),
        ..Default::default()
    });
    material.textures.volume = Some(MaterialVolumeTextures {
        thickness: Some("linear".into()),
        ..Default::default()
    });
    assets.material_instances[0].overrides.volume = Some(VolumeParameterOverrides {
        attenuation_distance: Some(VolumeAttenuationDistance::Infinite),
        ..Default::default()
    });
    // 镜像、父子非均匀组合的剪切和signed zero均按同次Cook原始f64保真。
    assets.meshes[0].submeshes[0].volume_transform = Some(ModelVolumeTransform {
        baked_from_mesh: [[-2.0, 0.0, 0.0], [0.5, 3.0, 0.0], [-0.0, 0.0, 4.0]],
    });
    (assets, options)
}

#[test]
fn e78_glass_v14_keeps_metric_bits_infinite_reset_and_original_shared_banks() {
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
    assert_eq!(
        loaded.assets.materials[0].textures,
        assets.materials[0].textures
    );
    let volume = loaded.assets.materials[0].surface.volume.unwrap();
    assert_eq!(volume.thickness.to_bits(), 1);
    assert_eq!(
        volume.attenuation_color.map(f32::to_bits),
        [-0.0f32, 0.5, 1.0].map(f32::to_bits)
    );
    assert_eq!(
        volume.attenuation_distance,
        VolumeAttenuationDistance::Finite(0.75)
    );
    let expected = assets.meshes[0].submeshes[0].volume_transform.unwrap();
    let actual = loaded.assets.meshes[0].submeshes[0]
        .volume_transform
        .unwrap();
    assert_eq!(
        actual.baked_from_mesh.map(|c| c.map(f64::to_bits)),
        expected.baked_from_mesh.map(|c| c.map(f64::to_bits))
    );
    assert!(
        loaded.assets.meshes[0].submeshes[1]
            .volume_transform
            .is_none(),
        "None不能补成Identity"
    );
    let library = CompiledMaterialLibrary::compile(&loaded.assets);
    assert!(library.issues().is_empty());
    let resolved = library.get("i").unwrap();
    assert_eq!(
        resolved.surface.volume.unwrap().attenuation_distance,
        VolumeAttenuationDistance::Infinite
    );
    assert_eq!(resolved.surface.volume.unwrap().thickness.to_bits(), 1);
    assert!(resolved.surface.clearcoat.is_some());
    assert!(resolved.surface.specular.is_some());
    assert_eq!(loaded.stats.environment_bank_count, 1);
    assert_eq!(
        loaded.assets.environments[0].rgba32f().as_ptr(),
        loaded.assets.environments[1].rgba32f().as_ptr()
    );
    assert_eq!(
        loaded.assets.textures[0].mips[0].rgba8.as_ptr(),
        loaded.assets.textures[1].mips[0].rgba8.as_ptr()
    );
    let again =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(encoded.metadata(), again.metadata());
    assert_eq!(encoded.payload(), again.payload());
}

#[test]
fn e78_glass_v14_strict_metric_budget_and_scene_assets_choose_highest_version() {
    let (assets, options) = package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let limits = RenderAssetPackageLimits {
        max_resolved_texture_name_bytes: encoded.stats().resolved_texture_name_bytes - 1,
        ..Default::default()
    };
    assert!(encode_render_asset_package(&assets, &options, limits).is_err());
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).is_err());
    let mut invalid = assets.clone();
    invalid.meshes[0].submeshes[0]
        .volume_transform
        .as_mut()
        .unwrap()
        .baked_from_mesh[0][0] = f64::NAN;
    assert!(encode_render_asset_package(&invalid, &options, Default::default()).is_err());
    invalid = assets.clone();
    invalid.materials[0]
        .surface
        .volume
        .as_mut()
        .unwrap()
        .attenuation_distance = VolumeAttenuationDistance::Finite(0.0);
    assert!(encode_render_asset_package(&invalid, &options, Default::default()).is_err());
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new(
            "known-primitive",
            CanvasSceneShape::Cube,
        )],
        ..Default::default()
    };
    scene.objects[0].material.use_inline = true;
    scene.objects[0].material.inline_surface.ior = Some(1.5);
    let joint =
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(
        u32::from_le_bytes(joint.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    // 纯inline零透射也是明确声明，资产空目录不能降版本或猜旧Runtime支持。
    scene.objects[0].material.inline_surface.transmission = Some(TransmissionParameters::default());
    for version in [0, 1, 12, 13] {
        assert!(validate_render_scene_package_version(&scene, version).is_err());
    }
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
    let empty = encode_render_asset_package_for_scene(
        &RenderAssetSnapshot::default(),
        &options,
        &scene,
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        u32::from_le_bytes(empty.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let (legacy, legacy_options) = clearcoat::package();
    let old = encode_render_asset_package(&legacy, &legacy_options, Default::default()).unwrap();
    assert_eq!(
        u32::from_le_bytes(old.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded =
        decode_render_asset_package(old.metadata(), old.payload(), Default::default()).unwrap();
    assert!(loaded.assets.materials[0].surface.transmission.is_none());
    assert!(loaded.assets.materials[0].surface.volume.is_none());
    assert!(
        loaded
            .assets
            .meshes
            .iter()
            .flat_map(|m| &m.submeshes)
            .all(|s| s.volume_transform.is_none())
    );
}
