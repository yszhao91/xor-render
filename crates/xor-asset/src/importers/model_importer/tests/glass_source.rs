//! 同capture/proof/十二槽/原节点metric；关闭拓扑假证明和全局材质缩放。
use super::super::*;
use super::glass_fixture;
use serde_json::json;

#[test]
fn static_v5_captures_baked_occurrences_before_an_external_volume_material_is_bound() {
    let mut fixture = glass_fixture::scene();
    fixture.json["materials"][1]["extensions"]
        .as_object_mut()
        .unwrap()
        .remove("KHR_materials_volume");
    let output = fixture
        .import(ModelImportSettings {
            scale: 2.0,
            preserve_static_metric: true,
            ..Default::default()
        })
        .unwrap();
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    assert!(model.materials.iter().all(|m| m.volume.is_none()));
    let plain = model
        .meshes
        .iter()
        .filter(|m| m.material_index.is_none())
        .collect::<Vec<_>>();
    assert_eq!(plain.len(), 2);
    for mesh in plain {
        let basis = mesh.volume_transform.unwrap().baked_from_mesh;
        match mesh.source.node {
            Some(1) => {
                // 祖先不均匀scale、负尺度与局部旋转：两个非零非对角项不能丢掉。
                let q = 0.38268343_f32 as f64;
                let w = 0.9238795_f32 as f64;
                assert!((basis[0][0] - (-8. * (1. - 2. * q * q))).abs() < 1e-12);
                assert!((basis[0][1] - (-24. * q * w)).abs() < 1e-12);
                assert!((basis[1][0] - (-24. * q * w)).abs() < 1e-12);
            }
            Some(2) => assert_eq!(basis, [[4., 0., 0.], [0., 6., 0.], [0., 0., 8.]]),
            node => panic!("未预期的来源节点 {node:?}"),
        }
    }
    let mut singular = transform::identity(1.);
    singular[1] = singular[0];
    assert!(glass::metric(singular, false).unwrap().is_none());
    assert!(glass::metric(singular, true).is_err());
    assert!(
        ModelImportSettings {
            dynamic: true,
            preserve_static_metric: true,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
}
#[test]
fn e78_glass_gltf_twelve_roles_and_per_primitive_metric_preserve_same_capture() {
    let mut f = glass_fixture::scene();
    let settings = ModelImportSettings {
        scale: 2.0,
        ..Default::default()
    };
    let output = f.import(settings.clone()).unwrap();
    let proof = output.source_proof.as_ref().unwrap();
    crate::verify_imported_source_proof(f.root.path(), &f.path, proof, 1 << 30).unwrap();
    assert_eq!(proof.external.len(), 2);
    assert_eq!(&output.data[8..10], &8u16.to_le_bytes());
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    let m = model
        .materials
        .iter()
        .find(|m| m.source_index == Some(1))
        .unwrap();
    assert_eq!(m.transmission.as_ref().unwrap().parameters.factor, 0.8);
    assert_eq!(m.volume.as_ref().unwrap().parameters.thickness, 0.25);
    let refs = m.texture_references().collect::<Vec<_>>();
    assert_eq!(refs.len(), 12);
    assert_eq!(refs[10].recipe, crate::TextureMipRecipe::LinearData);
    assert_eq!(refs[11].recipe, refs[10].recipe);
    assert_eq!(refs[10].uv_transform.scale, [-2.0, 0.0]);
    assert_eq!(refs[10].uv_transform.tex_coord, 1);
    assert!(!refs[11].sampler.is_default());
    assert_eq!(model.images.len(), 3);
    assert_eq!(m.tangent_texture_reference(), m.normal_texture.as_ref());
    let a = model
        .meshes
        .iter()
        .find(|m| m.source.node == Some(1) && m.material_index == Some(1))
        .unwrap();
    let b = model
        .meshes
        .iter()
        .find(|m| m.source.node == Some(2) && m.material_index == Some(1))
        .unwrap();
    let qz = f64::from(0.38268343f32);
    let qw = f64::from(0.9238795f32);
    let c = 1.0 - 2.0 * qz * qz;
    let s = 2.0 * qz * qw;
    // 独立作者TRS乘积；非均匀父尺度与旋转产生shear，不能丢成三个长度。
    let expected = [
        [-8.0 * c, -12.0 * s, 0.0],
        [-12.0 * s, 18.0 * c, 0.0],
        [0.0, 0.0, 8.0],
    ];
    for (actual, expected) in a
        .volume_transform
        .unwrap()
        .baked_from_mesh
        .iter()
        .flatten()
        .zip(expected.iter().flatten())
    {
        assert!((actual - expected).abs() < 1e-12);
    }
    assert_eq!(
        b.volume_transform.unwrap().baked_from_mesh,
        [[4.0, 0.0, 0.0], [0.0, 6.0, 0.0], [0.0, 0.0, 8.0]]
    );
    assert!(
        model
            .meshes
            .iter()
            .filter(|m| m.material_index.is_none())
            .all(|m| m.volume_transform.is_none())
    );
    let inverse = a.volume_transform.unwrap().inverse_linear().unwrap();
    for (column, inverse_column) in inverse.iter().enumerate() {
        for (row, _) in expected[0].iter().enumerate() {
            let value = expected
                .iter()
                .zip(inverse_column)
                .map(|(c, v)| c[row] * v)
                .sum::<f64>();
            assert!((value - f64::from(u8::from(column == row))).abs() < 1e-12);
        }
    }
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        output.data
    );
    let clean = f.json.clone();
    for (name, key, bad) in [
        (
            "KHR_materials_transmission",
            "transmissionFactor",
            json!(1.0000000001),
        ),
        (
            "KHR_materials_transmission",
            "transmissionTexture",
            json!({"index":99}),
        ),
        (
            "KHR_materials_transmission",
            "transmissionTexture",
            json!({"index":0,"texCoord":2}),
        ),
        (
            "KHR_materials_transmission",
            "transmissionTexture",
            json!(null),
        ),
        ("KHR_materials_volume", "thicknessFactor", json!(-1e-30)),
        ("KHR_materials_volume", "attenuationDistance", json!(1e-100)),
        ("KHR_materials_volume", "attenuationDistance", json!(0)),
        (
            "KHR_materials_volume",
            "attenuationColor",
            json!([1.000000001, 0, 1]),
        ),
        (
            "KHR_materials_volume",
            "thicknessTexture",
            json!({"index":0,"scale":1}),
        ),
        ("KHR_materials_volume", "unknown", json!(1)),
    ] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"][name][key] = bad;
        assert!(f.import(settings.clone()).is_err(), "{name}/{key}");
    }
    for incompatible in ["KHR_materials_unlit", "KHR_materials_pbrSpecularGlossiness"] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"][incompatible] = json!({});
        assert!(f.import(settings.clone()).is_err());
    }
    f.json = clean;
    f.json["materials"][1]["extensions"]
        .as_object_mut()
        .unwrap()
        .remove("KHR_materials_transmission");
    f.json["extensionsRequired"]
        .as_array_mut()
        .unwrap()
        .retain(|v| v.as_str() != Some("KHR_materials_transmission"));
    // schema允许volume孤立为inert，闭合网格只是作者算法前提，并未伪称拓扑已证。
    assert!(f.import(settings).is_ok());
}
