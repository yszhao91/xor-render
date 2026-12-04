//! 真实glTF→同源Cook→typed bank及实际面角生成，未执行的合同不充当验收。
use super::super::*;
use super::{static_fixture::Fixture, uv_fixture::dual_uv};
use serde_json::json;
#[test]
fn uv_gltf_override_normal_basis_and_v4_cook_roundtrip_are_lossless() {
    let f = dual_uv();
    let result = f.import(Default::default()).unwrap();
    assert!(result.source_proof.is_some());
    assert_eq!(
        u16::from_le_bytes(result.data[8..10].try_into().unwrap()),
        4
    );
    let model = decode_model_payload(&result.data, Default::default()).unwrap();
    let m = model
        .materials
        .iter()
        .find(|m| m.source_index == Some(1))
        .unwrap();
    let normal = m.normal_texture.unwrap();
    assert_eq!(normal.uv_transform.tex_coord, 1);
    assert_eq!(normal.uv_transform.scale, [-2.0, 3.0]);
    assert_eq!(
        m.base_color_texture.unwrap().uv_transform.tex_coord,
        0,
        "extension覆盖base选择"
    );
    assert_eq!(
        m.base_color_texture.unwrap().uv_transform.offset[0].to_bits(),
        (-0.0f32).to_bits()
    );
    assert_eq!(model.images.len(), 3, "不同UV仍仅一图片三语义bank");
    for (uv0, uv1) in model.meshes[0]
        .vertices
        .uvs
        .iter()
        .zip(&model.meshes[0].vertices.uv1)
    {
        assert_eq!(*uv1, [uv0[1], uv0[0]]);
    }
    for t in &model.meshes[0].vertices.tangents {
        assert!(t[0].abs() < 1e-6 && (t[1] - 1.0).abs() < 1e-6);
        assert_eq!(t[3], -1.0, "Mikk用原UV1，不烘旋转/负scale");
    }
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        result.data
    );
    let mut downgraded = result.data.clone();
    downgraded[8..10].copy_from_slice(&3u16.to_le_bytes());
    assert!(decode_model_payload(&downgraded, Default::default()).is_err());
    let options = ModelImporter::new()
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    assert_eq!(options.metadata["model_profile"], "static-uv01-v4");
    let defaults = Fixture::opaque().import(Default::default()).unwrap();
    assert_eq!(
        u16::from_le_bytes(defaults.data[8..10].try_into().unwrap()),
        2
    );
    assert_eq!(
        encode_model_payload(
            &decode_model_payload(&defaults.data, Default::default()).unwrap(),
            Default::default()
        )
        .unwrap(),
        defaults.data
    );
}
#[test]
fn uv_corner_expansion_keeps_second_set_seams_and_flat_alignment() {
    let positions = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let uv0 = vec![
        [0.0, 0.0],
        [1.0, 0.0],
        [0.0, 1.0],
        [0.0, 0.0],
        [1.0, 0.0],
        [0.0, 1.0],
    ];
    let uv1 = vec![
        [0.0, 0.0],
        [0.0, 1.0],
        [1.0, 0.0],
        [0.25, 0.25],
        [0.25, 1.25],
        [1.25, 0.25],
    ];
    let (v, i, _) = geometry::complete_uvs(
        positions.clone(),
        Some(vec![[0.0, 0.0, 1.0]; 6]),
        Some(vec![[1.0, 0.0, 0.0, 1.0]; 6]),
        geometry::GeometryUvs {
            uv0: Some(uv0.clone()),
            uv1: Some(uv1.clone()),
            normal_set: 0,
        },
        vec![0, 1, 2, 3, 4, 5],
        true,
        false,
        Default::default(),
    )
    .unwrap();
    assert_eq!(v.positions.len(), 6, "只不同UV1的缝也不合并");
    for (&source, target) in i.iter().zip(0..6) {
        assert_eq!(v.uv1[source as usize], uv1[target]);
    }
    let (flat, indices, _) = geometry::complete_uvs(
        positions,
        None,
        None,
        geometry::GeometryUvs {
            uv0: Some(uv0),
            uv1: Some(uv1.clone()),
            normal_set: 1,
        },
        vec![0, 1, 2, 3, 4, 5],
        true,
        true,
        Default::default(),
    )
    .unwrap();
    for (&source, expected) in indices.iter().zip(&uv1) {
        assert_eq!(flat.uv1[source as usize], *expected);
    }
}
#[test]
fn uv_required_sets_invalid_transforms_and_joint_bank_limits_fail_closed() {
    for change in 0..5 {
        let mut f = dual_uv();
        match change {
            0 => {
                f.json["meshes"][0]["primitives"][0]["attributes"]
                    .as_object_mut()
                    .unwrap()
                    .remove("TEXCOORD_1");
            }
            1 => {
                f.json["materials"][1]["normalTexture"]["extensions"]["KHR_texture_transform"]
                    ["texCoord"] = json!(2)
            }
            2 => {
                f.json["materials"][1]["normalTexture"]["extensions"]["KHR_texture_transform"]
                    ["scale"] = json!([1])
            }
            3 => {
                f.json["materials"][1]["normalTexture"]["extensions"]["KHR_texture_transform"]
                    ["rotation"] = serde_json::Value::Null
            }
            _ => f.json["materials"][1]["normalTexture"]["extensions"]["UNKNOWN"] = json!({}),
        }
        assert!(f.import(Default::default()).is_err());
    }
    let f = dual_uv();
    let result = f.import(Default::default()).unwrap();
    let limits = ModelImportLimits {
        max_output_bytes: result.data.len() as u64 - 1,
        ..Default::default()
    };
    assert!(decode_model_payload(&result.data, limits).is_err());
    assert!(decode_model_payload(
        &result.data,
        ModelImportLimits {
            max_working_bytes: 0,
            ..Default::default()
        }
    )
    .is_err());
    let mut model = decode_model_payload(&result.data, Default::default()).unwrap();
    model.meshes[0].vertices.uv1.pop();
    assert!(encode_model_payload(&model, Default::default()).is_err());
}
