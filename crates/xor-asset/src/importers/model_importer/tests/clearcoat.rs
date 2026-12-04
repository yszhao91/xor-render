//! 真实外部BIN/PNG和required扩展，经同源Cook完整往返模型v6。
use super::super::*;
use super::uv_fixture;
use serde_json::json;
#[test]
fn clearcoat_gltf_required_three_roles_uv_frames_proof_and_model6_are_strict() {
    let mut f = uv_fixture::dual_uv();
    f.json["extensionsUsed"] = json!(["KHR_texture_transform", "KHR_materials_clearcoat"]);
    f.json["extensionsRequired"] = f.json["extensionsUsed"].clone();
    f.json["samplers"] = json!([{"magFilter":9728,"minFilter":9986,"wrapS":33071,"wrapT":33648}]);
    f.json["textures"][0]["sampler"] = json!(0);
    f.json["materials"][1]["extensions"] = json!({"KHR_materials_clearcoat":{
        "clearcoatFactor":0.7,"clearcoatRoughnessFactor":0.3,
        "clearcoatTexture":{"index":0},"clearcoatRoughnessTexture":{"index":0,"texCoord":1},
        "clearcoatNormalTexture":{"index":0,"scale":-2.0,"extensions":{"KHR_texture_transform":{"texCoord":1,"offset":[0.25,-0.0],"rotation":0.5,"scale":[-2,3]}}}
    }});
    // 无base normal时实际Mikk来源必须是coat UV1，而不是固定UV0。
    f.json["materials"][1]
        .as_object_mut()
        .unwrap()
        .remove("normalTexture");
    let output = f.import(Default::default()).unwrap();
    let proof = output.source_proof.unwrap();
    crate::verify_imported_source_proof(f.root.path(), &f.path, &proof, 1 << 30).unwrap();
    assert_eq!(proof.external.len(), 2);
    assert_eq!(&output.data[8..10], &6u16.to_le_bytes());
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    let material = model
        .materials
        .iter()
        .find(|m| m.source_index == Some(1))
        .unwrap();
    let coat = material.clearcoat.as_ref().unwrap();
    assert_eq!(
        coat.parameters,
        crate::ClearcoatParameters {
            factor: 0.7,
            roughness: 0.3,
            normal_scale: -2.0
        }
    );
    assert_eq!(coat.roughness_texture.unwrap().uv_transform.tex_coord, 1);
    assert_eq!(
        material.tangent_texture_reference().unwrap(),
        coat.normal_texture.as_ref().unwrap()
    );
    assert!(!coat.factor_texture.unwrap().sampler.is_default());
    assert_eq!(model.images.len(), 3); // 5+3槽同图片用途去重，不复制八张源。
    assert!(model
        .images
        .iter()
        .filter(|i| !matches!(i.recipe, crate::TextureMipRecipe::Color { .. }))
        .all(|i| !i.texture.srgb));
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        output.data
    );
    let mut forged = output.data.clone();
    forged[8..10].copy_from_slice(&5u16.to_le_bytes());
    assert!(decode_model_payload(&forged, Default::default()).is_err());
    let tight = ModelImportLimits {
        max_working_bytes: output.data.len() as u64,
        ..Default::default()
    };
    assert!(decode_model_payload(&output.data, tight).is_err());
    let clean = f.json.clone();
    for (key, bad) in [
        ("clearcoatFactor", json!(1.1)),
        ("clearcoatTexture", json!({"index":10})),
        ("clearcoatNormalTexture", json!({"index":0,"texCoord":2})),
        ("clearcoatRoughnessTexture", json!({"index":0,"scale":2})),
        ("clearcoatNormalTexture", json!(null)),
    ] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"]["KHR_materials_clearcoat"][key] = bad;
        assert!(f.import(Default::default()).is_err(), "{key}");
    }
    f.json = clean.clone();
    f.json["textures"][0]["source"] = json!(99);
    assert!(f.import(Default::default()).is_err()); // required豁免不得跳过核心索引验证。
    f.json = clean;
    f.json["extensionsRequired"] = json!(["KHR_materials_iridescence"]);
    assert!(f.import(Default::default()).is_err());
    let legacy = super::fixture::Source::triangle()
        .import(&Default::default())
        .unwrap();
    let bytes = encode_model_payload(&legacy, Default::default()).unwrap();
    assert_eq!(&bytes[8..10], &2u16.to_le_bytes());
    assert_eq!(
        encode_model_payload(
            &decode_model_payload(&bytes, Default::default()).unwrap(),
            Default::default()
        )
        .unwrap(),
        bytes
    );
}
