//! 发光扩展要在真实导入、编码和借用预检路径都保留。
use super::super::*;
use super::surface_fixture;
use serde_json::json;

const EXT: &str = "KHR_materials_emissive_strength";

#[test]
fn gltf_emissive_multiplier_survives_cook_and_rejects_downgrade() {
    for (value, expected) in [
        (json!({}), 1.0),
        (json!({"emissiveStrength":0}), 0.0),
        (json!({"emissiveStrength":1.65}), 1.65),
    ] {
        let mut f = surface_fixture::source();
        f.json["extensionsUsed"]
            .as_array_mut()
            .unwrap()
            .push(json!(EXT));
        f.json["extensionsRequired"] = f.json["extensionsUsed"].clone();
        f.json["materials"][1]["emissiveFactor"] = json!([0.25, 0.5, 1.0]);
        f.json["materials"][1]["extensions"][EXT] = value;
        let mut payload = f.import(Default::default()).unwrap().data;
        assert_eq!(&payload[8..10], &14u16.to_le_bytes());
        validate_encoded_model_payload(&payload, Default::default()).unwrap();
        let model = decode_model_payload(&payload, Default::default()).unwrap();
        let m = model
            .materials
            .iter()
            .find(|m| m.source_index == Some(1))
            .unwrap();
        assert_eq!(m.emissive_strength, Some(expected));
        assert_eq!(m.emissive_factor, [0.25, 0.5, 1.0]);
        payload[8..10].copy_from_slice(&13u16.to_le_bytes());
        assert!(validate_encoded_model_payload(&payload, Default::default()).is_err());
    }
}

#[test]
fn invalid_emissive_definitions_are_rejected_before_rounding() {
    for value in [
        json!(null),
        json!([]),
        json!({"emissiveStrength":null}),
        json!({"emissiveStrength":-1e-50}),
        json!({"emissiveStrength":1e-50}),
        json!({"emissiveStrength":1e50}),
        json!({"emissiveStrength":"2"}),
        json!({"emissiveStrenght":1.0}),
    ] {
        let mut f = surface_fixture::source();
        f.json["materials"][1]["extensions"][EXT] = value;
        assert!(f.import(Default::default()).is_err());
    }
    let m = json!({"extensions":{"KHR_materials_unlit":{},(EXT):{}}});
    assert!(material_extensions::emissive_strength(&m).is_err());
}
