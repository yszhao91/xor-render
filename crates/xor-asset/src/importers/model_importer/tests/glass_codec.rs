//! 版本/tag/metric借用前拒绝；旧模型和Some(default)presence保持。
use super::super::*;
use super::{glass_fixture, specular_fixture};
use serde_json::json;
#[test]
fn e78_glass_model8_borrowed_limits_metric_tags_and_legacy_bytes_are_strict() {
    let output = glass_fixture::source().import(Default::default()).unwrap();
    let limits = ModelImportLimits {
        max_output_bytes: output.data.len() as u64,
        ..Default::default()
    };
    validate_encoded_model_payload(&output.data, limits).unwrap();
    assert!(validate_encoded_model_payload(
        &output.data,
        ModelImportLimits {
            max_output_bytes: limits.max_output_bytes - 1,
            ..limits
        }
    )
    .is_err());
    for version in [2u16, 6, 7] {
        let mut wire = output.data.clone();
        wire[8..10].copy_from_slice(&version.to_le_bytes());
        assert!(validate_encoded_model_payload(&wire, Default::default()).is_err());
    }
    for wire in [
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["transmission"]["factor"] = json!(f32::NAN.to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["volume"]["distance"]["tag"] = json!(2)
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["volume"]["distance"] = json!({"tag":0,"bits":1})
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["volume"]["distance"] = json!({"tag":1,"bits":0})
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["meshes"][0]["volume_transform"] = json!(null)
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["meshes"][0]
                .as_object_mut()
                .unwrap()
                .remove("volume_transform");
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["meshes"][0]["volume_transform"] = json!([0u64, 0, 0, 0, 0, 0, 0, 0, 0])
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["meshes"][0]["volume_transform"][0] = json!(f64::INFINITY.to_bits())
        }),
        specular_fixture::rewrite(&output.data, |j| {
            j["materials"][0]["volume"]["texture"]["recipe"] =
                serde_json::to_value(crate::TextureMipRecipe::Color {
                    alpha: crate::TextureAlphaFilter::Independent,
                })
                .unwrap()
        }),
    ] {
        assert!(validate_encoded_model_payload(&wire, Default::default()).is_err());
    }
    let old = super::fixture::Source::triangle()
        .import(&Default::default())
        .unwrap();
    let old_wire = encode_model_payload(&old, Default::default()).unwrap();
    assert_eq!(&old_wire[8..10], &2u16.to_le_bytes());
    assert_eq!(
        encode_model_payload(
            &decode_model_payload(&old_wire, Default::default()).unwrap(),
            Default::default()
        )
        .unwrap(),
        old_wire
    );
    assert!(old.meshes.iter().all(|m| m.volume_transform.is_none()));
    let mut presence = old;
    presence.materials[0].transmission = Some(ModelTransmissionData {
        parameters: Default::default(),
        factor_texture: None,
    });
    presence.materials[0].volume = Some(ModelVolumeData {
        parameters: Default::default(),
        thickness_texture: None,
    });
    assert!(encode_model_payload(&presence, Default::default()).is_err()); // 未捕获不是identity。
    for m in &mut presence.meshes {
        m.volume_transform = Some(crate::ModelVolumeTransform::identity());
    }
    let wire = encode_model_payload(&presence, Default::default()).unwrap();
    assert_eq!(&wire[8..10], &8u16.to_le_bytes());
    assert_eq!(
        decode_model_payload(&wire, Default::default()).unwrap(),
        presence
    );
    let metadata = u64::from_le_bytes(wire[10..18].try_into().unwrap());
    let bank = u64::from_le_bytes(wire[18..26].try_into().unwrap());
    let peak = 58 + metadata + bank * 2 + 72 * presence.meshes.len() as u64;
    let exact = ModelImportLimits {
        max_working_bytes: peak,
        ..Default::default()
    };
    validate_encoded_model_payload(&wire, exact).unwrap();
    assert!(validate_encoded_model_payload(
        &wire,
        ModelImportLimits {
            max_working_bytes: peak - 1,
            ..exact
        }
    )
    .is_err());
    let mut singular = crate::ModelVolumeTransform::identity();
    singular.baked_from_mesh[1] = singular.baked_from_mesh[0];
    assert!(singular.validate().is_err());
    let large = crate::ModelVolumeTransform {
        baked_from_mesh: [[f64::MAX, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    assert!(large.validate().is_ok()); // 逆确实finite，按原矩阵规则，不凭尺度猜非法。
}
