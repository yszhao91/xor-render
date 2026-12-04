//! 完整同捕获十五槽、规范required、两套UV与严格切线资格。
use super::super::*;
use super::surface_fixture;
use serde_json::json;
#[test]
fn e80_surface_gltf_required_15_slots_same_capture_and_tangent_qualification() {
    let mut f = surface_fixture::source();
    let output = f.import(Default::default()).unwrap();
    assert_eq!(&output.data[8..10], &10u16.to_le_bytes());
    let proof = output.source_proof.as_ref().unwrap();
    crate::verify_imported_source_proof(f.root.path(), &f.path, proof, 1 << 30).unwrap();
    assert_eq!(proof.external.len(), 2);
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    let m = model
        .materials
        .iter()
        .find(|m| m.source_index == Some(1))
        .unwrap();
    let refs = m.texture_references().collect::<Vec<_>>();
    assert_eq!(refs.len(), 15);
    assert_eq!(refs[12].recipe, crate::TextureMipRecipe::LinearData);
    assert_eq!(
        refs[13].recipe,
        crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::Independent
        }
    );
    assert_eq!(refs[14].recipe, crate::TextureMipRecipe::LinearData);
    assert_eq!(refs[12].uv_transform.tex_coord, 0);
    assert_eq!(refs[13].uv_transform.tex_coord, 1);
    assert_eq!(refs[12].uv_transform.scale, [-2.0, 0.0]);
    assert_eq!(
        refs[12].uv_transform.offset[1].to_bits(),
        (-0.0f32).to_bits()
    );
    assert!(!refs[12].sampler.is_default());
    assert_eq!(m.tangent_texture_reference(), m.normal_texture.as_ref());
    assert_eq!(model.images.len(), 3); // 十五引用仍是同一源图三个实际用途。
    assert!(model
        .images
        .iter()
        .all(|i| i.texture.srgb == matches!(i.recipe, crate::TextureMipRecipe::Color { .. })));
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        output.data
    );
    let clean = f.json.clone();
    for (ext, key, bad) in [
        (
            "KHR_materials_anisotropy",
            "anisotropyStrength",
            json!(1.000000001),
        ),
        (
            "KHR_materials_anisotropy",
            "anisotropyRotation",
            json!(1e100),
        ),
        (
            "KHR_materials_anisotropy",
            "anisotropyTexture",
            json!({"index":99}),
        ),
        (
            "KHR_materials_anisotropy",
            "anisotropyTexture",
            json!({"index":0,"texCoord":2}),
        ),
        (
            "KHR_materials_anisotropy",
            "anisotropyTexture",
            json!({"index":0,"scale":1.0}),
        ),
        (
            "KHR_materials_sheen",
            "sheenColorFactor",
            json!([0.0, 1.000000001, 0.0]),
        ),
        ("KHR_materials_sheen", "sheenRoughnessFactor", json!(-1e-30)),
        ("KHR_materials_sheen", "sheenColorTexture", json!(null)),
        (
            "KHR_materials_sheen",
            "sheenRoughnessTexture",
            json!({"index":0,"extensions":{"KHR_texture_transform":{"scale":[1.0,null]}}}),
        ),
        ("KHR_materials_sheen", "unknown", json!(1)),
    ] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"][ext][key] = bad;
        assert!(f.import(Default::default()).is_err(), "{ext}.{key}");
    }
    for conflict in ["KHR_materials_unlit", "KHR_materials_pbrSpecularGlossiness"] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"][conflict] = json!({});
        assert!(f.import(Default::default()).is_err());
    }
    f.json = clean.clone();
    f.json["materials"][1]
        .as_object_mut()
        .unwrap()
        .remove("normalTexture");
    // 只有coatNormal和UV不足以证明KHR作者切线空间，strength0也不豁免MUST。
    f.json["materials"][1]["extensions"]["KHR_materials_anisotropy"]["anisotropyStrength"] =
        json!(0);
    assert!(f.import(Default::default()).is_err());
    f.json["meshes"][0]["primitives"][0]["attributes"]["TANGENT"] = json!(2);
    assert!(f.import(Default::default()).is_ok());
    f.json["meshes"][0]["primitives"][0]["attributes"]
        .as_object_mut()
        .unwrap()
        .remove("NORMAL");
    assert!(f.import(Default::default()).is_err());
    f.json = clean.clone();
    f.json["textures"][0]["source"] = json!(99);
    assert!(f.import(Default::default()).is_err()); // required精确豁免仍走核心索引校验。
    f.json = clean;
    f.json["materials"][0]["extensions"]["KHR_materials_sheen"] =
        json!({"sheenColorFactor":[2.0,0.0,0.0]});
    assert!(f.import(Default::default()).is_err()); // 非选中定义也必须符合法定schema。
}
