use super::*;

#[test]
fn gltf_alpha_modes_thresholds_preserve_authored_coverage_semantics() {
    let raw: serde_json::Value = serde_json::from_str(r#"{"asset":{"version":"2.0"},"materials":[{}, {"alphaMode":"MASK"}, {"alphaMode":"MASK","alphaCutoff":1.25}, {"alphaMode":"BLEND"}]}"#).unwrap();
    let parsed = gltf::Gltf::from_slice(&serde_json::to_vec(&raw).unwrap()).unwrap();
    let model = material::collect(
        &parsed.document,
        &raw,
        &[0, 1, 2, 3].into_iter().collect(),
        false,
        &[],
    )
    .unwrap();
    assert_eq!(model[0].alpha_mode, crate::MaterialAlphaMode::Opaque);
    assert_eq!(model[1].alpha_mode, crate::MaterialAlphaMode::Mask);
    assert_eq!(model[1].alpha_cutoff, 0.5);
    assert_eq!(model[2].alpha_cutoff, 1.25);
    assert_eq!(model[3].alpha_mode, crate::MaterialAlphaMode::Blend);
}

#[test]
fn gltf_double_sided_preserves_source_identity() {
    let raw: serde_json::Value = serde_json::from_str(
        r#"{"asset":{"version":"2.0"},"materials":[{"doubleSided":true},{}]}"#,
    )
    .unwrap();
    let parsed = gltf::Gltf::from_slice(&serde_json::to_vec(&raw).unwrap()).unwrap();
    let materials = material::collect(
        &parsed.document,
        &raw,
        &[0, 1].into_iter().collect(),
        false,
        &[],
    )
    .unwrap();
    assert!(materials[0].double_sided);
    assert!(!materials[1].double_sided);
    assert_eq!(materials[1].source_index, Some(1));
}

#[path = "tests/alpha_coverage.rs"]
mod alpha_coverage;
#[path = "tests/fixture.rs"]
mod fixture;
#[path = "tests/geometry_contract.rs"]
mod geometry_contract;
#[path = "tests/mask_probability.rs"]
mod mask_probability;
#[path = "tests/memory_glb.rs"]
mod memory_glb;
#[path = "tests/untextured_tangents.rs"]
mod untextured_tangents;

#[path = "tests/invalid_frames.rs"]
mod invalid_frames;
#[path = "tests/static_bridge.rs"]
mod static_bridge;
#[path = "tests/static_fixture.rs"]
pub(super) mod static_fixture;
#[path = "tests/strict_bridge.rs"]
mod strict_bridge;
#[path = "tests/tangent_completion.rs"]
mod tangent_completion;
#[path = "tests/tangent_precision.rs"]
mod tangent_precision;

#[test]
fn importer_and_default_settings_are_stable() {
    let importer = ModelImporter::new();
    assert_eq!(importer.extensions(), &["gltf", "glb"]);
    let settings = ModelImportSettings::default();
    assert!(settings.import_materials);
    assert!(settings.import_textures);
    assert!(settings.import_animations);
    assert!(settings.generate_tangents);
    assert!(!settings.merge_meshes);
    assert_eq!(settings.scale, 1.0);
}

#[test]
fn custom_settings_are_retained() {
    let importer = ModelImporter::new().with_settings(ModelImportSettings {
        import_materials: false,
        import_textures: false,
        import_animations: false,
        generate_tangents: false,
        merge_meshes: true,
        scale: 2.0,
        ..Default::default()
    });
    assert!(!importer.default_settings.import_materials);
    assert_eq!(importer.default_settings.scale, 2.0);
}

#[test]
fn model_payload_round_trips_through_typed_banks() {
    let model = fixture::Source::triangle()
        .import(&Default::default())
        .unwrap();
    let bytes = encode_model_payload(&model, Default::default()).unwrap();
    assert_eq!(
        decode_model_payload(&bytes, Default::default()).unwrap(),
        model
    );
}

#[path = "tests/uv_coordinates.rs"]
mod uv_coordinates;
#[path = "tests/uv_fixture.rs"]
mod uv_fixture;

#[path = "tests/clearcoat.rs"]
mod clearcoat;
#[path = "tests/normal_statistics.rs"]
mod normal_statistics;
#[path = "tests/normal_statistics_fixture.rs"]
mod normal_statistics_fixture;

#[path = "tests/glass_codec.rs"]
mod glass_codec;
#[path = "tests/glass_fixture.rs"]
mod glass_fixture;
#[path = "tests/glass_source.rs"]
mod glass_source;
#[path = "tests/specular.rs"]
mod specular;
#[path = "tests/specular_fixture.rs"]
mod specular_fixture;

#[path = "tests/emissive.rs"]
mod emissive;
#[path = "tests/surface_codec.rs"]
mod surface_codec;
#[path = "tests/surface_fixture.rs"]
mod surface_fixture;
#[path = "tests/surface_source.rs"]
mod surface_source;

#[path = "tests/dynamic_codec.rs"]
mod dynamic_codec;
#[path = "tests/dynamic_fixture.rs"]
mod dynamic_fixture;
#[path = "tests/dynamic_geometry.rs"]
mod dynamic_geometry;
#[path = "tests/dynamic_source.rs"]
mod dynamic_source;
#[path = "tests/morph.rs"]
mod morph;
