use super::*;
use crate::{
    texture_role_asset_key, texture_role_recipe_from_suffix, AssetId, TextureMipProvenance,
};

#[test]
fn coverage_metadata_wire_and_role_identity_keep_exact_cutoff_factor_and_reject_invalid_values() {
    let value = recipe(0.5, 1.0);
    let metadata = value.metadata_value().unwrap();
    assert_eq!(metadata, "color-alpha-coverage-v2:3f000000:3f800000");
    assert_eq!(Recipe::from_metadata(Some(&metadata)).unwrap(), value);
    let key = texture_role_asset_key(&AssetId::from_u64(7), value).unwrap();
    assert_eq!(
        texture_role_recipe_from_suffix(key.split_once('#').unwrap().1).unwrap(),
        value
    );
    assert_ne!(
        key,
        texture_role_asset_key(&AssetId::from_u64(7), recipe(0.5, 0.75)).unwrap()
    );
    assert_ne!(
        key,
        texture_role_asset_key(&AssetId::from_u64(7), recipe(0.25, 1.0)).unwrap()
    );
    let unique = [value, recipe(0.5, 0.75), recipe(0.25, 1.0)]
        .into_iter()
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(unique.len(), 3);
    assert_eq!(
        Alpha::cutoff_coverage(-0.0, -0.0).unwrap(),
        Alpha::cutoff_coverage(0.0, 0.0).unwrap()
    );
    for invalid in [
        "color-alpha-coverage-v2:3F000000:3f800000",
        "color-alpha-coverage-v2:3f00000:3f800000",
        "color-alpha-coverage-v2:3f000000:3f800000:0",
        "color-alpha-coverage-v2:80000000:3f800000",
        "color-alpha-coverage-v2:7fc00000:3f800000",
        "color-alpha-coverage-v2:3f000000:3f800001",
    ] {
        assert!(Recipe::from_metadata(Some(invalid)).is_err(), "{invalid}");
    }
    for (cutoff, factor) in [
        (f32::NAN, 1.0),
        (f32::INFINITY, 1.0),
        (-0.1, 1.0),
        (0.5, -0.1),
        (0.5, 1.01),
    ] {
        assert!(Alpha::cutoff_coverage(cutoff, factor).is_err());
    }
    let payload = filtered([2, 1], &[[255, 0, 0, 255], [0, 0, 255, 0]], value, 0);
    let wire = payload.encode().unwrap();
    assert_eq!(&wire[..8], b"XORTEX12");
    assert_eq!(&wire[9..13], &[1, 2, 0, 6]);
    assert_eq!(&wire[13..17], &0.5f32.to_bits().to_le_bytes());
    assert_eq!(&wire[17..21], &1.0f32.to_bits().to_le_bytes());
    assert_eq!(
        TexturePayload::encoded_mip_provenance(&wire).unwrap(),
        payload.mip_provenance
    );
    assert_eq!(TexturePayload::decode(&wire).unwrap(), payload);
    assert!(TextureMipProvenance::v1(value).is_err());
    assert!(TextureMipProvenance::from_wire(2, 6).is_err());
    let mut serialized = serde_json::to_value(payload.mip_provenance.unwrap()).unwrap();
    serialized["version"] = 1.into();
    let forged: TextureMipProvenance = serde_json::from_value(serialized).unwrap();
    assert!(forged.validate(true).is_err());
    for (offset, replacement) in [(10, 1), (12, 1), (16, 0xff), (20, 0xff)] {
        let mut bad = wire.clone();
        bad[offset] = replacement;
        assert!(
            TexturePayload::validate_encoded(&bad).is_err(),
            "offset={offset}"
        );
    }
    assert!(TexturePayload::validate_encoded(&wire[..20]).is_err());
    let mut tail = wire;
    tail.push(0);
    assert!(TexturePayload::validate_encoded(&tail).is_err());
}
