//! flat/UV1/Mikk角点key携带全部权重；零权重索引亦不可越界。
use super::super::*;
use super::dynamic_fixture::Fixture;
use serde_json::json;
#[test]
fn e79_skinning_corner_reindex_eight_influences_and_joint_bounds_are_paired() {
    let mut f = Fixture::new();
    f.geometry(true);
    let imported = f.import().unwrap();
    let model = decode_model_payload(&imported.data, Default::default()).unwrap();
    let mesh = &model.meshes[0];
    let binding = mesh.skin_binding.as_ref().unwrap();
    assert_eq!(std::mem::size_of::<ModelSkinVertex>(), 48);
    assert_eq!(mesh.vertices.positions.len(), 6);
    assert_eq!(mesh.vertices.positions[0], mesh.vertices.positions[3]);
    assert_eq!(binding.vertices[0].weights[..2], [0.25, 0.75]);
    assert_eq!(binding.vertices[3].weights[..2], [0.75, 0.25]);
    assert_eq!(mesh.vertices.uv1.len(), 6);
    assert_eq!(
        binding.joint_bounds[0],
        Some(ModelJointBounds {
            min: [0., 0., 0.],
            max: [1., 1., 0.]
        })
    );
    let mut full = Fixture::new();
    for _ in 0..6 {
        full.json["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"duplicate"}));
    }
    full.json["nodes"][0]["children"] = json!([4, 1, 5, 6, 7, 8, 9, 10]);
    full.json["skins"][0]["joints"] = json!([3, 2, 5, 6, 7, 8, 9, 10]);
    for set in 0..2 {
        let bytes = (0..3)
            .flat_map(|_| (set * 4..set * 4 + 4).flat_map(|j| (j as u16).to_le_bytes()))
            .collect::<Vec<_>>();
        let j = full.accessor("VEC4", 5123, 3, &bytes);
        let w = full.floats("VEC4", 4, &[0.125; 12], false);
        full.json["meshes"][0]["primitives"][0]["attributes"][format!("JOINTS_{set}")] = json!(j);
        full.json["meshes"][0]["primitives"][0]["attributes"][format!("WEIGHTS_{set}")] = json!(w);
    }
    let imported = full.import().unwrap();
    let model = decode_model_payload(&imported.data, Default::default()).unwrap();
    assert_eq!(
        model.meshes[0].skin_binding.as_ref().unwrap().vertices[0].joints,
        [0, 1, 2, 3, 4, 5, 6, 7]
    );
    full.json["meshes"][0]["primitives"][0]["attributes"]["JOINTS_2"] =
        full.json["meshes"][0]["primitives"][0]["attributes"]["JOINTS_1"].clone();
    assert!(full.import().is_err());
    let mut invalid = Fixture::new();
    let j = invalid.json["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"]
        .as_u64()
        .unwrap() as usize;
    let v = invalid.json["accessors"][j]["bufferView"].as_u64().unwrap() as usize;
    let offset = invalid.json["bufferViews"][v]["byteOffset"]
        .as_u64()
        .unwrap() as usize;
    invalid.bin[offset + 4..offset + 6].copy_from_slice(&65535u16.to_le_bytes());
    assert!(invalid.import().is_err());
}
