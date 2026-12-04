//! 真源→同捕获proof→typed载荷的少量合并合同；不冒充GPU画质验收。
use super::super::*;
use super::static_fixture::{base64, Fixture};
use sha2::{Digest, Sha256};
#[test]
fn static_uv0_selected_node_roles_default_factors_and_source_capture() {
    let fixture = Fixture::new();
    let output = fixture
        .import(ModelImportSettings {
            scale: 2.0,
            ..Default::default()
        })
        .unwrap();
    let proof = output.source_proof.unwrap();
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    assert_eq!(model.source_kind, ModelSourceKind::StaticScene);
    assert_eq!(model.selected_scene, Some(0));
    assert_eq!(model.source_material_count, 2);
    assert_eq!(
        model
            .materials
            .iter()
            .map(|m| m.source_index)
            .collect::<Vec<_>>(),
        [Some(1), None]
    );
    let material = &model.materials[0];
    assert_eq!(material.roughness_factor.to_bits(), 0.0f32.to_bits());
    assert_eq!(material.normal_scale, -2.0);
    assert_eq!(material.occlusion_strength, 0.25);
    assert_eq!(material.alpha_cutoff, 1.25);
    assert_ne!(material.base_color_texture, material.emissive_texture);
    assert_eq!(
        material.base_color_texture.unwrap().recipe,
        crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::cutoff_coverage(1.25, 1.0).unwrap(),
        }
    );
    assert_eq!(
        material.emissive_texture.unwrap().recipe,
        crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::Independent,
        }
    );
    assert_eq!(
        material.metallic_roughness_texture,
        material.occlusion_texture
    );
    assert_ne!(material.normal_texture, material.base_color_texture);
    assert_eq!(
        model.images.len(),
        4,
        "同图MASK基础色与发光色是不同真实用途"
    );
    for image in &model.images {
        assert_eq!(image.texture.mips.len(), 2);
        image.texture.validate().unwrap();
    }
    for mesh in &model.meshes {
        assert_eq!(mesh.source.node, Some(1));
        assert_eq!(mesh.source.mesh, 0);
        assert_eq!(mesh.vertices.positions[0], [4.0, 6.0, 0.0]);
        assert_eq!(mesh.vertices.positions[1], [0.0, 6.0, 0.0]);
        assert_eq!(mesh.vertices.tangents[0], [-1.0, 0.0, 0.0, -1.0]);
        assert_eq!(mesh.indices, [0, 2, 1]);
    }
    assert_eq!(
        proof
            .external
            .iter()
            .map(|s| s.project_path.as_str())
            .collect::<Vec<_>>(),
        ["Models/mesh.bin", "Textures/shared.png"]
    );
    assert_eq!(
        proof.main.sha256,
        <[u8; 32]>::from(Sha256::digest(std::fs::read(&fixture.path).unwrap()))
    );
    assert_eq!(
        proof.external[1].sha256,
        <[u8; 32]>::from(Sha256::digest(&fixture.png))
    );
    let reference = material.normal_texture.unwrap();
    let suffix = reference.asset_key("Models/static.gltf").unwrap();
    assert_eq!(
        ModelTextureReference::from_suffix(suffix.split_once('#').unwrap().1).unwrap(),
        reference
    );
    assert!(ModelTextureReference::from_suffix("image:00:normal-y-plus-v1").is_err());
    assert!(ModelTextureReference::from_suffix("image:0:normal-y-minus-v1").is_err());
}
#[test]
fn static_uv0_external_data_uri_and_glb_images_use_identical_authors() {
    let mut external = Fixture::new();
    external.mesh_library();
    let output = external.import(Default::default()).unwrap();
    let expected = decode_model_payload(&output.data, Default::default()).unwrap();
    assert_eq!(expected.source_kind, ModelSourceKind::MeshLibrary);
    assert_eq!(expected.selected_scene, None);
    assert!(expected.meshes.iter().all(|m| m.source.node.is_none()));
    let mut data = Fixture::new();
    data.mesh_library();
    data.json["images"][0] =
        serde_json::json!({"uri":format!("data:image/png;base64,{}",base64(&data.png))});
    data.json["buffers"][0]["uri"] = serde_json::json!(format!(
        "data:application/octet-stream;base64,{}",
        base64(&data.bin)
    ));
    let output = data.import(Default::default()).unwrap();
    assert!(output.source_proof.unwrap().external.is_empty());
    assert_eq!(
        decode_model_payload(&output.data, Default::default()).unwrap(),
        expected
    );
    let mut glb = Fixture::new();
    glb.mesh_library();
    glb.glb();
    let importer = ModelImporter::new();
    let options = importer
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    let output = importer
        .import_with_source_proof(&glb.path, &options, Some(glb.root.path()))
        .unwrap();
    assert!(output.source_proof.unwrap().external.is_empty());
    assert_eq!(
        decode_model_payload(&output.data, Default::default()).unwrap(),
        expected
    );
}
#[test]
fn static_uv0_binary_floatbits_damage_and_zero_budgets_are_strict() {
    let fixture = Fixture::new();
    let output = fixture.import(Default::default()).unwrap();
    let mut model = decode_model_payload(&output.data, Default::default()).unwrap();
    model.meshes[0].vertices.uvs[0][0] = -0.0;
    model.materials[0].normal_scale = -f32::MAX;
    let bytes = encode_model_payload(&model, Default::default()).unwrap();
    let recovered = decode_model_payload(&bytes, Default::default()).unwrap();
    assert_eq!(
        recovered.meshes[0].vertices.uvs[0][0].to_bits(),
        (-0.0f32).to_bits()
    );
    assert_eq!(
        recovered.materials[0].normal_scale.to_bits(),
        (-f32::MAX).to_bits()
    );
    assert!(
        decode_model_payload(br#"{"meshes":[],"materials":[]}"#, Default::default())
            .unwrap_err()
            .to_string()
            .contains("RequiresRecook")
    );
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(decode_model_payload(&bad, Default::default()).is_err());
    assert!(decode_model_payload(&bytes[..bytes.len() - 1], Default::default()).is_err());
    assert!(encode_model_payload(
        &model,
        ModelImportLimits {
            max_output_bytes: 0,
            ..Default::default()
        }
    )
    .is_err());
    assert!(decode_model_payload(
        &bytes,
        ModelImportLimits {
            max_records: 0,
            ..Default::default()
        }
    )
    .is_err());
    fixture.write();
    let importer = ModelImporter::new().with_limits(ModelImportLimits {
        max_source_bytes: 0,
        ..Default::default()
    });
    assert!(importer
        .load_model(&fixture.path, &Default::default())
        .is_err());
    let importer = ModelImporter::new().with_limits(ModelImportLimits {
        max_working_bytes: 4096,
        ..Default::default()
    });
    let options = importer
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    assert!(importer
        .import_with_source_proof(&fixture.path, &options, Some(fixture.root.path()))
        .is_err());
}
