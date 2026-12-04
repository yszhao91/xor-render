//! 真实Model10银行在Arc/大geometry之前拒错；不靠修改摘要逃过语义检查。
use super::super::*;
use super::{dynamic_fixture, specular_fixture, surface_fixture};
use serde_json::json;
#[test]
fn e80_surface_model10_borrowed_limits_dynamic9_and_legacy_presence_are_strict() {
    let output = surface_fixture::source()
        .import(Default::default())
        .unwrap();
    let exact = ModelImportLimits {
        max_output_bytes: output.data.len() as u64,
        ..Default::default()
    };
    validate_encoded_model_payload(&output.data, exact).unwrap();
    assert!(validate_encoded_model_payload(
        &output.data,
        ModelImportLimits {
            max_output_bytes: exact.max_output_bytes - 1,
            ..exact
        }
    )
    .is_err());
    for version in [2u16, 8, 9] {
        let mut old = output.data.clone();
        old[8..10].copy_from_slice(&version.to_le_bytes());
        assert!(validate_encoded_model_payload(&old, Default::default()).is_err());
    }
    for wire in [
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["anisotropy"] = json!(null)
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["anisotropy"]["factors"][0] = json!(f32::NAN.to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["anisotropy"]["factors"][1] = json!(f32::INFINITY.to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["sheen"]["factors"][0] = json!(2.0f32.to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["sheen"]["factors"][3] = json!((-1.0f32).to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["anisotropy"]["texture"]["recipe"] =
                serde_json::to_value(crate::TextureMipRecipe::Color {
                    alpha: crate::TextureAlphaFilter::Independent,
                })
                .unwrap()
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["sheen"]["textures"][0]["recipe"] =
                serde_json::to_value(crate::TextureMipRecipe::LinearData).unwrap()
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["sheen"]["unknown"] = json!(true)
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["anisotropy"]["texture"]["uv_transform"]["tex_coord"] = json!(2)
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["images"].as_array_mut().unwrap().pop().unwrap();
        }),
    ] {
        assert!(validate_encoded_model_payload(&wire, Default::default()).is_err());
    }
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    let json_len = u64::from_le_bytes(output.data[10..18].try_into().unwrap());
    let payload_len = u64::from_le_bytes(output.data[18..26].try_into().unwrap());
    let metric_bytes = model
        .meshes
        .iter()
        .filter(|m| m.volume_transform.is_some())
        .count() as u64
        * 72;
    let peak = 58 + json_len + payload_len * 2 + metric_bytes;
    let joint = ModelImportLimits {
        max_working_bytes: peak,
        ..Default::default()
    };
    validate_encoded_model_payload(&output.data, joint).unwrap();
    assert!(validate_encoded_model_payload(
        &output.data,
        ModelImportLimits {
            max_working_bytes: peak - 1,
            ..joint
        }
    )
    .is_err());
    let legacy = super::fixture::Source::triangle()
        .import(&Default::default())
        .unwrap();
    let old = encode_model_payload(&legacy, Default::default()).unwrap();
    assert_eq!(&old[8..10], &2u16.to_le_bytes());
    let decoded = decode_model_payload(&old, Default::default()).unwrap();
    assert!(decoded
        .materials
        .iter()
        .all(|m| m.anisotropy.is_none() && m.sheen.is_none()));
    assert_eq!(
        encode_model_payload(&decoded, Default::default()).unwrap(),
        old
    );
    let mut explicit = legacy;
    explicit.materials[0].anisotropy = Some(ModelAnisotropyData {
        parameters: Default::default(),
        texture: None,
    });
    explicit.materials[0].sheen = Some(ModelSheenData {
        parameters: Default::default(),
        color_texture: None,
        roughness_texture: None,
    });
    explicit.materials[0]
        .anisotropy
        .as_mut()
        .unwrap()
        .parameters
        .rotation = -0.0;
    let wire = encode_model_payload(&explicit, Default::default()).unwrap();
    assert_eq!(&wire[8..10], &10u16.to_le_bytes());
    let decoded = decode_model_payload(&wire, Default::default()).unwrap();
    assert_eq!(decoded, explicit);
    assert_eq!(
        decoded.materials[0]
            .anisotropy
            .as_ref()
            .unwrap()
            .parameters
            .rotation
            .to_bits(),
        (-0.0f32).to_bits()
    );
    let mut dynamic = dynamic_fixture::Fixture::new();
    dynamic.animations();
    let output = dynamic.import().unwrap();
    assert_eq!(&output.data[8..10], &9u16.to_le_bytes());
    let original = decode_model_payload(&output.data, Default::default()).unwrap();
    dynamic.json["materials"] = json!([{"extensions":{"KHR_materials_sheen":{}}}]);
    dynamic.json["meshes"][0]["primitives"][0]["material"] = json!(0);
    dynamic.json["extensionsUsed"] = json!(["KHR_materials_sheen"]);
    dynamic.json["extensionsRequired"] = dynamic.json["extensionsUsed"].clone();
    let output = dynamic.import().unwrap();
    assert_eq!(&output.data[8..10], &10u16.to_le_bytes());
    let decoded = decode_model_payload(&output.data, Default::default()).unwrap();
    assert_eq!(decoded.dynamic_scene, original.dynamic_scene);
    assert_eq!(
        decoded.meshes[0].skin_binding,
        original.meshes[0].skin_binding
    );
    assert_eq!(
        encode_model_payload(&decoded, Default::default()).unwrap(),
        output.data
    );
}
