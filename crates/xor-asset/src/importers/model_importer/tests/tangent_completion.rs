//! 显式补全的真实冷入口、Cook身份、来源门禁及缺角解析；不是GPU画质证明。
use super::super::*;
use super::{fixture::Source, static_fixture::Fixture};
use sha2::{Digest, Sha256};

fn complete_settings() -> ModelImportSettings {
    ModelImportSettings {
        tangent_policy: ModelTangentPolicy::CompleteUvDegenerate,
        ..Default::default()
    }
}
fn collapsed_source() -> Source {
    let mut source = Source::triangle();
    source.positions[2] = [0.0, 1.0, 0.0];
    source.normals = Some(vec![[0.0, 0.0, 1.0]; 3]);
    source.uvs = Some(vec![[0.0; 2]; 3]);
    source.normal_texture = Some(0);
    source
}

#[test]
fn uv_degenerate_policy_cooks_real_source_and_persists_diagnostics_without_stale_strict_reuse() {
    let mut fixture = Fixture::new();
    fixture.bin[120..132].fill(0);
    for primitive in fixture.json["meshes"][0]["primitives"]
        .as_array_mut()
        .unwrap()
    {
        primitive["attributes"]
            .as_object_mut()
            .unwrap()
            .remove("TANGENT");
    }
    fixture.write();
    let mut pipeline = crate::ImportPipeline::new()
        .with_metadata_root(fixture.root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(ModelImporter::new()));
    let id = AssetId::from_u64(6042);
    let strict = ImportOptions::default();
    assert!(pipeline
        .cook_as(id, &fixture.path, &strict, "tangent-policy/1", 1 << 20)
        .is_err());
    assert_eq!(pipeline.get_version(&id), None);
    let mut complete = strict.clone();
    complete
        .metadata
        .insert("tangent_policy".into(), "complete_uv_degenerate".into());
    let first = pipeline
        .cook_as(id, &fixture.path, &complete, "tangent-policy/1", 1 << 20)
        .unwrap();
    let model = decode_model_payload(&first.data, Default::default()).unwrap();
    assert_eq!(model.meshes[0].indices.len(), 3);
    assert_eq!(model.images.len(), 4, "法线贴图及五槽角色闭包不能删掉");
    assert_eq!(
        model.meshes[0].tangent_diagnostics,
        ModelTangentDiagnostics {
            policy: ModelTangentPolicy::CompleteUvDegenerate,
            missing_corners: 3,
            inherited_corners: 0,
            completed_corners: 3,
            precision_recovered_corners: 0,
        }
    );
    assert_eq!(model.meshes[1].tangent_diagnostics.missing_corners, 0);
    assert_eq!(
        decode_model_payload(
            &encode_model_payload(&model, Default::default()).unwrap(),
            Default::default()
        )
        .unwrap(),
        model
    );
    assert!(pipeline
        .cook_as(id, &fixture.path, &strict, "tangent-policy/1", 1 << 20)
        .is_err());
    assert_eq!(pipeline.get_version(&id), Some(first.version));
    assert_eq!(
        pipeline
            .cook_as(id, &fixture.path, &complete, "tangent-policy/1", 1 << 20)
            .unwrap()
            .version,
        first.version
    );
    drop(pipeline);
    let mut restored = crate::ImportPipeline::new()
        .with_metadata_root(fixture.root.path())
        .unwrap();
    restored.register_importer(Arc::new(ModelImporter::new()));
    let again = restored
        .cook_as(id, &fixture.path, &complete, "tangent-policy/1", 1 << 20)
        .unwrap();
    assert_eq!(again.version, first.version);
    assert_eq!(again.data, first.data);
    let normalized = ModelImporter::new()
        .normalize_options(&strict)
        .unwrap()
        .into_owned();
    assert_eq!(normalized.metadata["tangent_policy"], "strict");
    complete
        .metadata
        .insert("tangent_policy".into(), "automatic".into());
    assert!(ModelImporter::new().normalize_options(&complete).is_err());
}

#[test]
fn missing_corner_resolution_preserves_healthy_bits_and_never_averages_seams_or_handedness() {
    // 这是解析器单元输入，Some来自真实Mikk健康面；None只控制待解析角，不冒充库回调。
    let mut vertices = VertexData {
        uv1: Vec::new(),
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        tangents: Vec::new(),
    };
    let healthy = tangents::generate(&vertices, &[0, 1, 2]);
    vertices
        .positions
        .extend([[0.0, 0.0, 0.0], [2.0, 1.0, 0.0], [1.0, 2.0, 0.0]]);
    vertices.normals.extend([[0.0, 0.0, 1.0]; 3]);
    vertices.uvs.extend([[0.0, 0.0], [0.0, 0.0], [0.5, 0.5]]);
    let indices = [0, 1, 2, 3, 4, 5];
    let mut generated = healthy.clone();
    generated.extend([None; 3]);
    let (resolved, report) = tangents::complete(
        &vertices,
        &indices,
        generated.clone(),
        ModelTangentPolicy::CompleteUvDegenerate,
    )
    .unwrap();
    assert_eq!(
        resolved[..3]
            .iter()
            .map(|t| t.map(f32::to_bits))
            .collect::<Vec<_>>(),
        healthy
            .iter()
            .map(|t| t.unwrap().map(f32::to_bits))
            .collect::<Vec<_>>()
    );
    assert_eq!(report.inherited_corners, 1);
    assert_eq!(report.completed_corners, 2);
    assert_eq!(
        resolved[3].map(f32::to_bits),
        healthy[0].unwrap().map(f32::to_bits)
    );
    // 同位置但UV不同是缝，不能继承；仅本角变为几何补全。
    vertices.uvs[3] = [0.25, 0.25];
    vertices.uvs[4] = [0.25, 0.25];
    let (_, seam) = tangents::complete(
        &vertices,
        &indices,
        generated,
        ModelTangentPolicy::CompleteUvDegenerate,
    )
    .unwrap();
    assert_eq!(seam.inherited_corners, 0);
    assert_eq!(seam.completed_corners, 3);
    // 两健康面的同一PN/UV角有不同手性，是歧义而不是平均机会。
    vertices.uvs[3] = [0.0, 0.0];
    vertices.uvs[4] = [0.0, 0.0];
    let mut mirrored = healthy.clone();
    mirrored.extend(healthy.iter().map(|t| {
        t.map(|mut t| {
            t[3] = -t[3];
            t
        })
    }));
    mirrored.extend([None; 3]);
    let (resolved, ambiguous) = tangents::complete(
        &vertices,
        &[0, 1, 2, 0, 1, 2, 3, 4, 5],
        mirrored.clone(),
        ModelTangentPolicy::CompleteUvDegenerate,
    )
    .unwrap();
    assert_eq!(ambiguous.inherited_corners, 0);
    assert_eq!(ambiguous.completed_corners, 3);
    for (actual, original) in resolved[..6].iter().zip(mirrored[..6].iter()) {
        assert_eq!(
            actual.map(f32::to_bits),
            original.unwrap().map(f32::to_bits)
        );
    }
    assert!(resolved[6..].iter().all(|t| t[3] == 1.0));
}

#[test]
fn complete_uv_policy_keeps_author_rejections_and_does_not_promote_nonzero_uv_area() {
    let settings = complete_settings();
    let model = collapsed_source().import(&settings).unwrap();
    assert_eq!(model.meshes[0].tangent_diagnostics.completed_corners, 3);
    for tangent in [
        [0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        [1.0, 0.0, 0.0, 0.0],
    ] {
        let mut source = collapsed_source();
        source.tangents = Some(vec![tangent; 3]);
        assert!(source.import(&settings).is_err());
    }
    let mut source = collapsed_source();
    source.uvs = None;
    assert!(source.import(&settings).is_err());
    let mut source = collapsed_source();
    source.normals = Some(vec![[0.0; 3]; 3]);
    assert!(source.import(&settings).is_err());
    let mut source = collapsed_source();
    source.positions[2] = [2.0, 0.0, 0.0];
    assert!(source.import(&settings).is_err());
    let mut source = collapsed_source();
    source.uvs = Some(vec![[0.0, 0.0], [1e-25, 0.0], [0.0, 1e-25]]);
    assert!(
        source.import(&settings).is_err(),
        "f32下溢不能掩盖f64中的非零UV面积"
    );
    assert!(collapsed_source()
        .import(&ModelImportSettings {
            generate_tangents: false,
            ..settings
        })
        .is_err());
}

#[test]
fn legacy_v2_zero_diagnostics_and_corrupt_completion_metadata_are_cold_validated() {
    let legacy = Source::triangle().import(&Default::default()).unwrap();
    let encoded = encode_model_payload(&legacy, Default::default()).unwrap();
    let without_diagnostics = rewrite_metadata(&encoded, |json| {
        for mesh in json["meshes"].as_array_mut().unwrap() {
            mesh.as_object_mut().unwrap().remove("tangent_diagnostics");
        }
    });
    assert_eq!(
        decode_model_payload(&without_diagnostics, Default::default()).unwrap(),
        legacy
    );
    let complete = collapsed_source().import(&complete_settings()).unwrap();
    let bytes = encode_model_payload(&complete, Default::default()).unwrap();
    for (missing, inherited, completed, policy) in [
        (4, 0, 4, "complete_uv_degenerate"),
        (3, 1, 3, "complete_uv_degenerate"),
        (3, 0, 3, "strict"),
    ] {
        let malformed = rewrite_metadata(&bytes, |json| {
            json["meshes"][0]["tangent_diagnostics"] = serde_json::json!({"policy":policy,"missing_corners":missing,"inherited_corners":inherited,"completed_corners":completed});
        });
        assert!(decode_model_payload(&malformed, Default::default()).is_err());
    }
    let mut corrupt = complete;
    corrupt.meshes[0].tangent_diagnostics.inherited_corners = 1;
    assert!(encode_model_payload(&corrupt, Default::default()).is_err());
}

fn rewrite_metadata(bytes: &[u8], change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let json_len = u64::from_le_bytes(bytes[10..18].try_into().unwrap()) as usize;
    let mut json: serde_json::Value = serde_json::from_slice(&bytes[58..58 + json_len]).unwrap();
    change(&mut json);
    let json = serde_json::to_vec(&json).unwrap();
    let mut output = bytes[..58].to_vec();
    output[10..18].copy_from_slice(&(json.len() as u64).to_le_bytes());
    output.extend(json);
    output.extend_from_slice(&bytes[58 + json_len..]);
    let digest = Sha256::digest(&output[58..]);
    output[26..58].copy_from_slice(&digest);
    output
}
