//! V12联合HDR与涂层、严格借用门和旧Scene来源语义合同。
use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use xor_asset::{
    ClearcoatParameterOverrides, ClearcoatParameters, ClearcoatTextureCoordinates,
    ClearcoatTextureSamplers, MaterialClearcoatTextures, TextureUvTransform,
};

pub(super) fn package() -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let (mut assets, _) = fixture::package();
    let material = &mut assets.materials[0];
    material.surface.unlit = false;
    material.surface.clearcoat = Some(ClearcoatParameters {
        factor: f32::from_bits(1),
        roughness: f32::from_bits(0.35f32.to_bits() + 1),
        normal_scale: -2.0,
    });
    material.textures.clearcoat = Some(MaterialClearcoatTextures {
        factor: Some("linear".into()),
        roughness: Some("linear".into()),
        normal: Some("linear".into()),
        samplers: ClearcoatTextureSamplers::from_slots([
            Some(TextureSamplerDescriptor::default()),
            None,
            Some(TextureSamplerDescriptor::default()),
        ]),
        coordinates: ClearcoatTextureCoordinates::from_slots([
            None,
            Some(TextureUvTransform::default()),
            Some(TextureUvTransform {
                tex_coord: 1,
                offset: [-0.0, 0.25],
                rotation: 0.75,
                scale: [-2.0, 0.0],
            }),
        ]),
    });
    assets.material_instances[0].overrides.clearcoat = Some(ClearcoatParameterOverrides {
        factor: Some(-0.0),
        normal_scale: Some(-0.0),
        roughness: None,
    });
    assets.material_instances[0].overrides.textures.clearcoat = Some(MaterialClearcoatTextures {
        samplers: ClearcoatTextureSamplers::from_slots([
            None,
            Some(TextureSamplerDescriptor::default()),
            None,
        ]),
        coordinates: ClearcoatTextureCoordinates::from_slots([
            None,
            None,
            Some(TextureUvTransform::default()),
        ]),
        ..Default::default()
    });
    let env = RenderEnvironmentAsset::from_payload(
        "scene",
        "hdr",
        39,
        xor_asset::EnvironmentPayload::from_rgba32f(
            2,
            1,
            Arc::from([
                [-0.0, f32::from_bits(1), 1024.0, 1.0],
                [65504.0, 1.0 / 3.0, 1e-12, 1.0],
            ]),
            Default::default(),
        )
        .unwrap(),
    )
    .unwrap();
    assets.environments = vec![
        env.clone(),
        env.with_identity("scene", "alias", 41).unwrap(),
    ];
    let options = RuntimeRenderOptions::new(ProductionRendererConfig {
        specular_aa: SpecularAaMode::TextureFootprint,
        ..Default::default()
    })
    .unwrap();
    (assets, options)
}
fn bits(p: ClearcoatParameters) -> [u32; 3] {
    [
        p.factor.to_bits(),
        p.roughness.to_bits(),
        p.normal_scale.to_bits(),
    ]
}

#[test]
fn e75_clearcoat_v12_preserves_layer_bits_inheritance_and_original_hdr_banks() {
    let (assets, options) = package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(loaded.options, options);
    assert_eq!(
        bits(loaded.assets.materials[0].surface.clearcoat.unwrap()),
        bits(assets.materials[0].surface.clearcoat.unwrap())
    );
    assert_eq!(
        loaded.assets.materials[0].textures,
        assets.materials[0].textures
    );
    let overrides = loaded.assets.material_instances[0]
        .overrides
        .clearcoat
        .unwrap();
    assert_eq!(overrides.factor.unwrap().to_bits(), (-0.0f32).to_bits());
    assert_eq!(
        overrides.normal_scale.unwrap().to_bits(),
        (-0.0f32).to_bits()
    );
    assert_eq!(overrides.roughness, None);
    let library = CompiledMaterialLibrary::compile(&loaded.assets);
    assert!(library.issues().is_empty());
    let material = library.get("i").unwrap();
    assert_eq!(
        bits(material.surface.clearcoat.unwrap()),
        [
            (-0.0f32).to_bits(),
            assets.materials[0]
                .surface
                .clearcoat
                .unwrap()
                .roughness
                .to_bits(),
            (-0.0f32).to_bits()
        ]
    );
    assert_eq!(
        material
            .textures
            .clearcoat
            .as_ref()
            .unwrap()
            .normal
            .as_deref(),
        Some("linear")
    );
    assert_eq!(
        material
            .textures
            .clearcoat
            .as_ref()
            .unwrap()
            .coordinates
            .normal,
        Some(TextureUvTransform::default())
    );
    let first = &loaded.assets.environments[0];
    let alias = &loaded.assets.environments[1];
    assert_eq!(first.rgba32f().as_ptr(), alias.rgba32f().as_ptr());
    assert_eq!(first.rgba16f_le().as_ptr(), alias.rgba16f_le().as_ptr());
    for (old, new) in assets.environments.iter().zip(&loaded.assets.environments) {
        assert_eq!(old.metadata(), new.metadata());
        assert_eq!(old.content_id(), new.content_id());
        assert_eq!(
            old.rgba32f()
                .iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>(),
            new.rgba32f()
                .iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>()
        );
    }
    assert_eq!(loaded.stats.environment_bank_count, 1);
    assert_eq!(
        loaded.assets.textures[0].mips[0].rgba8.as_ptr(),
        loaded.assets.textures[1].mips[0].rgba8.as_ptr()
    );
    let second =
        encode_render_asset_package(&loaded.assets, &loaded.options, Default::default()).unwrap();
    assert_eq!(second.metadata(), encoded.metadata());
    assert_eq!(second.payload(), encoded.payload());
}

#[test]
fn e75_clearcoat_v12_strict_borrowed_limits_and_scene_source_version_gate() {
    let (assets, options) = package();
    let encoded = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let limit = RenderAssetPackageLimits {
        max_resolved_texture_name_bytes: encoded.stats().resolved_texture_name_bytes - 1,
        ..Default::default()
    };
    assert!(
        encode_render_asset_package(&assets, &options, limit)
            .unwrap_err()
            .to_string()
            .contains("解析后纹理名称字节")
    );
    assert!(
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limit)
            .unwrap_err()
            .to_string()
            .contains("解析后纹理名称字节")
    );
    let limit = RenderAssetPackageLimits {
        max_decoded_payload_bytes: encoded.stats().decoded_unique_payload_bytes - 1,
        ..Default::default()
    };
    assert!(decode_render_asset_package(encoded.metadata(), encoded.payload(), limit).is_err());
    for invalid in [f32::NAN, f32::INFINITY, -0.1, 1.01] {
        let mut bad = assets.clone();
        bad.materials[0].surface.clearcoat.as_mut().unwrap().factor = invalid;
        assert!(encode_render_asset_package(&bad, &options, Default::default()).is_err());
    }
    let mut bad = assets.clone();
    bad.material_instances[0].overrides.unlit = Some(true);
    assert!(encode_render_asset_package(&bad, &options, Default::default()).is_err());
    let empty = RenderAssetSnapshot::default();
    let options = RuntimeRenderOptions::default();
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("primitive", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let old = encode_render_asset_package(&empty, &options, Default::default()).unwrap();
    let same = encode_render_asset_package_for_scene(&empty, &options, &scene, Default::default())
        .unwrap();
    assert_eq!(old.metadata(), same.metadata());
    assert_eq!(old.payload(), same.payload());
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
    scene.objects[0].material.slots = vec!["未用作者引用".into()];
    scene.objects[0].material.use_inline = true;
    let encoded =
        encode_render_asset_package_for_scene(&empty, &options, &scene, Default::default())
            .unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    validate_render_scene_package_version(&scene, loaded.package_version).unwrap();
    for version in [0, 1, 11] {
        assert!(validate_render_scene_package_version(&scene, version).is_err());
    }
    validate_render_scene_assets(&scene, &loaded.assets).unwrap();
    scene.objects[0].material.use_inline = false;
    assert!(validate_render_scene_assets(&scene, &loaded.assets).is_err());
    scene.objects[0].material.slots.clear();
    scene.objects[0].material.inline_surface.clearcoat = Some(ClearcoatParameters::default());
    assert!(validate_render_scene_package_version(&scene, 11).is_err());
    assert_eq!(
        u32::from_le_bytes(
            encode_render_asset_package_for_scene(&empty, &options, &scene, Default::default())
                .unwrap()
                .metadata()[8..12]
                .try_into()
                .unwrap()
        ),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
}
