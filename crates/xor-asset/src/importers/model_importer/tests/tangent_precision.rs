//! 真实Mikk薄面、独立数值恢复及Cook/typed身份；不把解析器注入值当库输出。
use super::super::*;
use super::{fixture::Source, static_fixture::Fixture};
use serde_json::json;

fn source() -> Source {
    // 固定官方DamagedHelmet face2923的作者f32原值：f32角权重为零而f64 UV面积非零。
    let mut s = Source::triangle();
    s.positions = vec![
        [-0.9138807, -0.60136485, 0.10413204],
        [-0.9130096, -0.60105085, 0.10783304],
        [-0.94466156, -0.61244285, -0.027454361],
    ];
    s.normals = Some(vec![
        [-0.40424818, 0.9144261, 0.019226661],
        [-0.40424818, 0.9144261, 0.019226661],
        [-0.8388317, -0.5438093, -0.02435377],
    ]);
    s.uvs = Some(vec![
        [0.443259, 1.877622],
        [0.444597, 1.877588],
        [0.395702, 1.878773],
    ]);
    s.normal_texture = Some(0);
    s
}
fn vertices(s: &Source) -> VertexData {
    VertexData {
        uv1: Vec::new(),
        positions: s.positions.clone(),
        normals: s
            .normals
            .as_ref()
            .unwrap()
            .iter()
            .map(|n| {
                let length = n.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>().sqrt();
                n.map(|v| (f64::from(v) / length) as f32)
            })
            .collect(),
        tangents: Vec::new(),
        uvs: s.uvs.clone().unwrap(),
    }
}
fn settings(policy: ModelTangentPolicy) -> ModelImportSettings {
    ModelImportSettings {
        tangent_policy: policy,
        ..Default::default()
    }
}

#[test]
fn actual_mikk_zero_weight_uses_uv_derivative_only_in_explicit_policy_and_preserves_healthy_bits() {
    let s = source();
    let v = vertices(&s);
    let actual = tangents::generate(&v, &s.indices);
    assert_eq!(actual[2], Some([0.0, 0.0, 0.0, -1.0]));
    for policy in [
        ModelTangentPolicy::Strict,
        ModelTangentPolicy::CompleteUvDegenerate,
    ] {
        assert!(s.import(&settings(policy)).is_err());
    }
    let (resolved, report) = tangents::complete(
        &v,
        &s.indices,
        actual.clone(),
        ModelTangentPolicy::CompleteGeneratedDegenerate,
    )
    .unwrap();
    for (resolved, actual) in resolved[..2].iter().zip(&actual[..2]) {
        assert_eq!(
            resolved.map(f32::to_bits),
            actual.unwrap().map(f32::to_bits)
        );
    }
    assert_eq!(report.missing_corners, 0);
    assert_eq!(report.precision_recovered_corners, 1);
    assert_eq!(resolved[2][3], -1.0);
    // 独立直接除det的f64公式，生产省略共同正尺度；恢复必须来自作者UV而非任意基。
    let p = s
        .positions
        .iter()
        .map(|p| p.map(f64::from))
        .collect::<Vec<_>>();
    let uv = s.uvs.as_ref().unwrap();
    let du1 = f64::from(uv[1][0]) - f64::from(uv[0][0]);
    let dv1 = f64::from(uv[1][1]) - f64::from(uv[0][1]);
    let du2 = f64::from(uv[2][0]) - f64::from(uv[0][0]);
    let dv2 = f64::from(uv[2][1]) - f64::from(uv[0][1]);
    let det = du1 * dv2 - dv1 * du2;
    let t: [f64; 3] =
        core::array::from_fn(|i| ((p[1][i] - p[0][i]) * dv2 - (p[2][i] - p[0][i]) * dv1) / det);
    let n = v.normals[2].map(f64::from);
    let along =
        t.iter().zip(n).map(|(t, n)| t * n).sum::<f64>() / n.iter().map(|n| n * n).sum::<f64>();
    let projected: [f64; 3] = core::array::from_fn(|i| t[i] - n[i] * along);
    let length = projected.iter().map(|v| v * v).sum::<f64>().sqrt();
    for (actual, projected) in resolved[2][..3].iter().zip(projected) {
        assert!((f64::from(*actual) - projected / length).abs() < 1e-7);
    }
    let model = s
        .import(&settings(ModelTangentPolicy::CompleteGeneratedDegenerate))
        .unwrap();
    assert_eq!(model.meshes[0].indices.len(), 3);
    assert_eq!(model.images.len(), 1, "法线图仍必须被真实导入");
    assert_eq!(model.meshes[0].tangent_diagnostics, report);
}

#[test]
fn precision_recovery_rejects_multiple_incidents_and_invalid_values_without_widening_uv_missing_rules(
) {
    let s = source();
    let v = vertices(&s);
    let actual = tangents::generate(&v, &s.indices);
    let policy = ModelTangentPolicy::CompleteGeneratedDegenerate;
    // 相同属性在两个面中参与，不能将平均/贡献问题降级成独立单面公式。
    let mut indices = s.indices.clone();
    indices.extend(&s.indices);
    let mut duplicate = actual.clone();
    duplicate.extend(&actual);
    assert!(tangents::complete(&v, &indices, duplicate, policy).is_err());
    // 解析器非法输入门禁；不是伪造Mikk实际回调结果。
    for bad in [
        [f32::NAN, 0.0, 0.0, -1.0],
        [0.0, 0.0, 0.0, 0.0],
        [v.normals[2][0], v.normals[2][1], v.normals[2][2], -1.0],
    ] {
        let mut invalid = actual.clone();
        invalid[2] = Some(bad);
        assert!(tangents::complete(&v, &s.indices, invalid, policy).is_err());
    }
    let mut absent = actual;
    absent[2] = None;
    assert!(
        tangents::complete(&v, &s.indices, absent, policy).is_err(),
        "非零UV的None不能走零UV补全"
    );
    let mut author = s;
    author.tangents = Some(vec![[0.0, 0.0, 0.0, -1.0]; 3]);
    assert!(
        author.import(&settings(policy)).is_err(),
        "显式作者坏T仍不能修复"
    );
    // 几何与UV有面积，但作者N使本角两边的切平面投影真正同向，f64权重也为0。
    let truly_zero = VertexData {
        uv1: Vec::new(),
        positions: vec![[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, -1.0, 0.0]],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        tangents: Vec::new(),
    };
    let generated = tangents::generate(&truly_zero, &[0, 1, 2]);
    assert_eq!(generated[0], Some([0.0, 0.0, 0.0, 1.0]));
    assert!(tangents::complete(&truly_zero, &[0, 1, 2], generated, policy).is_err());
}

fn cooked_fixture() -> Fixture {
    let s = source();
    let mut f = Fixture::new();
    f.bin.clear();
    for data in [&s.positions, s.normals.as_ref().unwrap()] {
        f.bin
            .extend(data.iter().flatten().flat_map(|v| v.to_le_bytes()));
    }
    f.bin.extend(
        s.uvs
            .as_ref()
            .unwrap()
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes()),
    );
    f.bin.extend(s.indices.iter().flat_map(|v| v.to_le_bytes()));
    f.json["buffers"][0]["byteLength"] = json!(f.bin.len());
    f.json["bufferViews"] = json!([{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":36},{"buffer":0,"byteOffset":72,"byteLength":24},{"buffer":0,"byteOffset":96,"byteLength":12}]);
    f.json["accessors"] = json!([{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-1,-1,-1],"max":[0,0,1]},{"bufferView":1,"componentType":5126,"count":3,"type":"VEC3"},{"bufferView":2,"componentType":5126,"count":3,"type":"VEC2"},{"bufferView":3,"componentType":5125,"count":3,"type":"SCALAR"}]);
    f.json["meshes"][0]["primitives"] =
        json!([{"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2},"indices":3,"material":1}]);
    f.write();
    f
}

#[test]
fn generated_policy_cook_identity_and_typed_precision_counts_preserve_old_defaults_and_atomic_failure(
) {
    let f = cooked_fixture();
    let mut pipeline = crate::ImportPipeline::new()
        .with_metadata_root(f.root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(ModelImporter::new()));
    let id = AssetId::from_u64(6043);
    let mut options = ImportOptions::default();
    options.metadata.insert(
        "tangent_policy".into(),
        "complete_generated_degenerate".into(),
    );
    let cooked = pipeline
        .cook_as(id, &f.path, &options, "tangent-policy/1", 1 << 20)
        .unwrap();
    let mut model = decode_model_payload(&cooked.data, Default::default()).unwrap();
    assert_eq!(
        model.meshes[0]
            .tangent_diagnostics
            .precision_recovered_corners,
        1
    );
    assert_eq!(model.meshes[0].tangent_diagnostics.missing_corners, 0);
    assert_eq!(model.images.len(), 4, "真实五槽三角色不删掉");
    assert_eq!(
        decode_model_payload(
            &encode_model_payload(&model, Default::default()).unwrap(),
            Default::default()
        )
        .unwrap(),
        model
    );
    for old in ["strict", "complete_uv_degenerate"] {
        options.metadata.insert("tangent_policy".into(), old.into());
        assert!(pipeline
            .cook_as(id, &f.path, &options, "tangent-policy/1", 1 << 20)
            .is_err());
        assert_eq!(pipeline.get_version(&id), Some(cooked.version));
    }
    let report = model.meshes[0].tangent_diagnostics;
    for invalid in [
        ModelTangentDiagnostics {
            policy: ModelTangentPolicy::CompleteUvDegenerate,
            ..report
        },
        ModelTangentDiagnostics {
            missing_corners: 3,
            completed_corners: 3,
            ..report
        },
        ModelTangentDiagnostics {
            precision_recovered_corners: 4,
            ..report
        },
    ] {
        model.meshes[0].tangent_diagnostics = invalid;
        assert!(encode_model_payload(&model, Default::default()).is_err());
    }
    // 同一旧v2诊断对象无新字段仍为0，不要求旧收据升级。
    let old: ModelTangentDiagnostics=serde_json::from_value(json!({"policy":"complete_uv_degenerate","missing_corners":3,"inherited_corners":0,"completed_corners":3})).unwrap();
    assert_eq!(old.precision_recovered_corners, 0);
    let normalized = ModelImporter::new()
        .with_settings(settings(ModelTangentPolicy::CompleteGeneratedDegenerate))
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    assert_eq!(
        normalized.metadata["tangent_policy"],
        "complete_generated_degenerate"
    );
}
