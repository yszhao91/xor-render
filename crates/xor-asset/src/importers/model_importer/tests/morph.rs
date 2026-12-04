//! 完整真实Importer/proof/选择性银行与角展开合同，不以typed模拟替代冷链。
use super::super::*;
use super::dynamic_fixture::Fixture;
use serde_json::json;
#[test]
fn e86_morph_real_import_preserves_52_targets_node_weights_corners_proof_and_model11() {
    let mut f = Fixture::new();
    let tangent = f.floats("VEC4", 4, &[1., 0., 0., 1.].repeat(3), false);
    f.json["meshes"][0]["primitives"][0]["attributes"]["TANGENT"] = json!(tangent);
    let indices = f.accessor(
        "SCALAR",
        5123,
        6,
        &[0u16, 1, 2, 2, 1, 0]
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    f.json["meshes"][0]["primitives"][0]["indices"] = json!(indices);
    let mut targets = Vec::new();
    let p = f.floats(
        "VEC3",
        3,
        &[0., 0., 0.25, 0.125, 0., 0., 0., 0.125, 0.],
        true,
    );
    targets.push(json!({"POSITION":p}));
    let n = f.floats("VEC3", 3, &[0.25, 0., 0.].repeat(3), false);
    let t = f.floats("VEC3", 3, &[0., 0.25, 0.].repeat(3), false);
    targets.push(json!({"NORMAL":n,"TANGENT":t}));
    let zero = f.floats("VEC3", 3, &[0.; 9], true);
    targets.extend((2..52).map(|_| json!({"POSITION":zero})));
    let plain = f.json["meshes"][0]["primitives"][0].clone();
    f.json["meshes"][0]["primitives"][0]["targets"] = json!(targets);
    // 同mesh无targets基元是规范零差值，不硬拒混合。
    f.json["meshes"][0]["primitives"]
        .as_array_mut()
        .unwrap()
        .push(plain);
    f.json["meshes"][0]["weights"] = json!(vec![0.; 52]);
    let mut weights = vec![0.; 52];
    weights[0] = -0.5;
    weights[51] = 2.;
    f.json["nodes"][1]["weights"] = json!(weights);
    let time = f.floats("SCALAR", 1, &[0., 2.], true);
    let values = f.floats("SCALAR", 1, &weights.repeat(2), false);
    f.json["animations"] = json!([{"samplers":[{"input":time,"output":values,"interpolation":"LINEAR"}],"channels":[{"sampler":0,"target":{"node":1,"path":"weights"}}]}]);
    let imported = f.import().unwrap();
    assert_eq!(
        u16::from_le_bytes(imported.data[8..10].try_into().unwrap()),
        11
    );
    let model = decode_model_payload(&imported.data, Default::default()).unwrap();
    let scene = model.dynamic_scene.as_ref().unwrap();
    let node = scene.nodes.iter().find(|n| n.source_index == 1).unwrap();
    assert_eq!(node.morph_weights, weights);
    assert!(
        matches!(&scene.clips[0].samplers[0].values,ModelAnimationValues::Scalars(v) if v==&weights.repeat(2))
    );
    let mesh = &model.meshes[0];
    assert_eq!(mesh.indices, [0, 1, 2, 3, 4, 5]);
    assert_eq!(mesh.morph_targets.len(), 52);
    assert_eq!(
        mesh.morph_targets[0].positions,
        [
            [0., 0., 0.25],
            [0.125, 0., 0.],
            [0., 0.125, 0.],
            [0., 0.125, 0.],
            [0.125, 0., 0.],
            [0., 0., 0.25]
        ]
    );
    assert!(mesh.morph_targets[0].normals.is_empty());
    assert!(mesh.morph_targets[0].tangents.is_empty());
    assert!(model.meshes[1].morph_targets.is_empty());
    assert_eq!(mesh.vertices.uv1.len(), 6);
    assert_eq!(mesh.skin_binding.as_ref().unwrap().vertices.len(), 6);
    assert!(mesh
        .vertices
        .tangents
        .iter()
        .all(|v| *v == [1., 0., 0., 1.]));
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        imported.data
    );
    let proof = imported.source_proof.unwrap();
    crate::verify_imported_source_proof(f.root.path(), &f.path, &proof, 1 << 30).unwrap();
    let encoded = encode_model_morph_targets(&mesh.morph_targets, 6, Default::default()).unwrap();
    let plan = plan_model_morph_targets(&encoded, Default::default()).unwrap();
    assert_eq!((plan.target_count(), plan.vertex_count()), (52, 6));
    assert_eq!(plan.into_targets().unwrap(), mesh.morph_targets);
    assert!(plan_model_morph_targets(&encoded[..encoded.len() - 1], Default::default()).is_err());
    let limits = ModelImportLimits {
        max_working_bytes: encoded.len() as u64,
        ..Default::default()
    };
    assert!(plan_model_morph_targets(&encoded, limits).is_err());
    let mut too_many = mesh.morph_targets.clone();
    too_many.resize(65, too_many[0].clone());
    assert!(encode_model_morph_targets(&too_many, 6, Default::default()).is_err());
    let mut bad = model.clone();
    bad.dynamic_scene
        .as_mut()
        .unwrap()
        .nodes
        .iter_mut()
        .find(|n| n.source_index == 1)
        .unwrap()
        .morph_weights
        .pop();
    assert!(encode_model_payload(&bad, Default::default()).is_err());
    f.json["nodes"][1]["weights"] = json!([1.]);
    assert!(f.import().is_err());
    let mut plain = Fixture::new();
    let baseline = plain.import().unwrap();
    assert_eq!(
        u16::from_le_bytes(baseline.data[8..10].try_into().unwrap()),
        9
    );
    let old = decode_model_payload(&baseline.data, Default::default()).unwrap();
    assert_eq!(
        encode_model_payload(&old, Default::default()).unwrap(),
        baseline.data
    );
    // base NORMAL本来缺失时，target同flat算法生成差值；并非作者通道一概重算。
    plain.json["meshes"][0]["primitives"][0]["attributes"]
        .as_object_mut()
        .unwrap()
        .remove("NORMAL");
    let p = plain.floats("VEC3", 3, &[0., 0., 0., 0., 0., 0., 0., 0., 0.5], true);
    plain.json["meshes"][0]["primitives"][0]["targets"] = json!([{"POSITION":p}]);
    let generated = plain.import().unwrap();
    let generated = decode_model_payload(&generated.data, Default::default()).unwrap();
    assert_eq!(generated.meshes[0].morph_targets[0].normals.len(), 3);
    assert_eq!(generated.meshes[0].morph_targets[0].tangents.len(), 3);
}
