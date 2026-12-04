//! 同捕获扩展、十槽闭包、选择性版本和大bank前借用语义拒绝。
use super::super::*;
use super::specular_fixture;
use serde_json::json;

#[test]
fn e77_specular_gltf_required_ten_slots_proof_and_model7_are_strict() {
    let mut f = specular_fixture::source();
    let output = f.import(Default::default()).unwrap();
    let proof = output.source_proof.as_ref().unwrap();
    crate::verify_imported_source_proof(f.root.path(), &f.path, proof, 1 << 30).unwrap();
    assert_eq!(proof.external.len(), 2);
    assert_eq!(&output.data[8..10], &7u16.to_le_bytes());
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    let m = model
        .materials
        .iter()
        .find(|m| m.source_index == Some(1))
        .unwrap();
    assert_eq!(m.ior, Some(0.0));
    let s = m.specular.as_ref().unwrap();
    assert_eq!(
        s.parameters,
        crate::SpecularParameters {
            factor: 0.25,
            color: [2.0, 0.0, 3.0]
        }
    );
    let refs = m.texture_references().collect::<Vec<_>>();
    assert_eq!(refs.len(), 10);
    assert_eq!(refs[8].recipe, crate::TextureMipRecipe::LinearData);
    assert!(matches!(
        refs[9].recipe,
        crate::TextureMipRecipe::Color { .. }
    ));
    assert_eq!(refs[8].uv_transform.tex_coord, 1);
    assert_eq!(refs[9].uv_transform.scale, [-2.0, 0.0]);
    assert_eq!(
        refs[9].uv_transform.offset[1].to_bits(),
        (-0.0f32).to_bits()
    );
    assert!(!refs[9].sampler.is_default());
    assert_eq!(m.tangent_texture_reference(), m.normal_texture.as_ref());
    assert_eq!(model.images.len(), 3); // 十槽仅三个源用途，不复制十张PNG或换sampler身份。
    assert!(model
        .images
        .iter()
        .all(|i| i.texture.srgb == matches!(i.recipe, crate::TextureMipRecipe::Color { .. })));
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        output.data
    );
    let clean = f.json.clone();
    for (key, bad) in [
        ("specularFactor", json!(1.000000001)),
        ("specularColorFactor", json!([1.0, -1e-30, 2.0])),
        ("specularColorFactor", json!([1.0, 2.0])),
        ("specularTexture", json!({"index":99})),
        ("specularTexture", json!({"index":0,"scale":1.0})),
        ("specularTexture", json!({"index":0,"texCoord":2})),
        (
            "specularColorTexture",
            json!({"index":0,"extensions":{"KHR_texture_transform":{"scale":[0.0, null]}}}),
        ),
        ("specularColorTexture", json!(null)),
        ("unknown", json!(1)),
    ] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"]["KHR_materials_specular"][key] = bad;
        assert!(f.import(Default::default()).is_err(), "{key}");
    }
    for ior in [json!(0.999999999), json!(-1.0), json!(1e100), json!(null)] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"]["KHR_materials_ior"]["ior"] = ior;
        assert!(f.import(Default::default()).is_err());
    }
    for name in [
        "KHR_materials_unlit",
        "KHR_materials_pbrSpecularGlossiness",
        "KHR_materials_iridescence",
    ] {
        f.json = clean.clone();
        f.json["materials"][1]["extensions"][name] = json!({});
        assert!(f.import(Default::default()).is_err(), "{name}");
    }
    f.json = clean.clone();
    f.json["textures"][0]["source"] = json!(99);
    assert!(f.import(Default::default()).is_err()); // 精确required豁免不越过核心索引门。
    f.json = clean;
    f.json["extensionsRequired"] = json!(["KHR_animation_pointer"]);
    assert!(f.import(Default::default()).is_err());
}

#[test]
fn e77_specular_model7_borrowed_preflight_and_legacy_payloads_keep_exact_limits() {
    let f = specular_fixture::source();
    let output = f.import(Default::default()).unwrap();
    validate_encoded_model_payload(&output.data, Default::default()).unwrap();
    let exact = ModelImportLimits {
        max_output_bytes: output.data.len() as u64,
        ..Default::default()
    };
    validate_encoded_model_payload(&output.data, exact).unwrap();
    let less = ModelImportLimits {
        max_output_bytes: exact.max_output_bytes - 1,
        ..exact
    };
    assert!(validate_encoded_model_payload(&output.data, less).is_err());
    let mut old = output.data.clone();
    old[8..10].copy_from_slice(&6u16.to_le_bytes());
    assert!(validate_encoded_model_payload(&old, Default::default()).is_err());
    for forged in [
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["ior"] = json!(0.5f32.to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["specular"]["factors"][0] = json!(f32::NAN.to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["specular"]["textures"][0]["recipe"] =
                serde_json::to_value(crate::TextureMipRecipe::Color {
                    alpha: crate::TextureAlphaFilter::Independent,
                })
                .unwrap()
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["specular"] = json!(null)
        }),
    ] {
        assert!(validate_encoded_model_payload(&forged, Default::default()).is_err());
    }
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    let refs: Vec<_> = model
        .materials
        .iter()
        .flat_map(MaterialData::texture_references)
        .collect();
    assert_eq!(refs[8].recipe, crate::TextureMipRecipe::LinearData);
    let legacy = super::fixture::Source::triangle()
        .import(&Default::default())
        .unwrap();
    let bytes = encode_model_payload(&legacy, Default::default()).unwrap();
    assert_eq!(&bytes[8..10], &2u16.to_le_bytes());
    let decoded = decode_model_payload(&bytes, Default::default()).unwrap();
    assert!(decoded
        .materials
        .iter()
        .all(|m| m.ior.is_none() && m.specular.is_none()));
    assert_eq!(
        encode_model_payload(&decoded, Default::default()).unwrap(),
        bytes
    );
    // 显式缺省扩展仍需v7，不能通过数值等默认丢掉作者presence。
    let mut presence = legacy;
    presence.materials[0].ior = Some(1.5);
    presence.materials[0].specular = Some(ModelSpecularData {
        parameters: Default::default(),
        factor_texture: None,
        color_texture: None,
    });
    let wire = encode_model_payload(&presence, Default::default()).unwrap();
    assert_eq!(&wire[8..10], &7u16.to_le_bytes());
    assert_eq!(
        decode_model_payload(&wire, Default::default()).unwrap(),
        presence
    );
}
