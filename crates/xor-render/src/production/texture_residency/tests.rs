use super::*;

#[test]
fn explicit_zero_survives_serialization_but_cannot_be_accepted() {
    let policy = MaterialTextureResidencyPolicy::MaxDimension(0);
    let encoded = serde_json::to_string(&policy).unwrap();
    let decoded: MaterialTextureResidencyPolicy = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, policy);
    assert!(decoded.validate().is_err());
    assert_eq!(
        MaterialTextureResidencyPolicy::default(),
        MaterialTextureResidencyPolicy::Full
    );
    assert!(MaterialTextureResidencyPolicy::MaxDimension(u32::MAX)
        .validate()
        .is_ok());
}

#[test]
fn e83_auto_texture_streaming_settings_keep_legacy_budgets_and_validate_original_numbers() {
    let defaults = MaterialTextureStreamingSettings::default();
    assert_eq!(defaults.soft_budget_bytes, 64 * 1024 * 1024);
    assert_eq!(defaults.max_upload_bytes_per_frame, 8 * 1024 * 1024);
    assert_eq!(defaults.texels_per_pixel, 1.0);
    assert_eq!(defaults.downshift_delay_frames, 8);
    for policy in [
        MaterialTextureResidencyPolicy::Full,
        MaterialTextureResidencyPolicy::MaxDimension(1),
    ] {
        assert!(defaults.validate_for_policy(policy, 1, 1).is_ok());
    }
    let auto = MaterialTextureResidencyPolicy::Auto;
    assert!(defaults
        .validate_for_policy(
            auto,
            defaults.soft_budget_bytes,
            defaults.max_upload_bytes_per_frame
        )
        .is_ok());
    assert_eq!(
        defaults
            .validate_for_policy(
                auto,
                defaults.soft_budget_bytes - 1,
                defaults.max_upload_bytes_per_frame
            )
            .unwrap_err()
            .field,
        "soft_budget_bytes"
    );
    assert_eq!(
        defaults
            .validate_for_policy(
                auto,
                defaults.soft_budget_bytes,
                defaults.max_upload_bytes_per_frame - 1
            )
            .unwrap_err()
            .field,
        "max_upload_bytes_per_frame"
    );
    let wire = serde_json::to_string(&(auto, defaults)).unwrap();
    assert_eq!(
        serde_json::from_str::<(
            MaterialTextureResidencyPolicy,
            MaterialTextureStreamingSettings
        )>(&wire)
        .unwrap(),
        (auto, defaults)
    );
    for bad in [f64::NAN, f64::INFINITY, 0.0, 0.124999999999, 16.00000000001] {
        assert!(MaterialTextureStreamingSettings::from_f64([1.0, 1.0, bad, 8.0]).is_err());
    }
    for bad in [0.0, 0.5, 1.5, -1.0, f64::INFINITY, u64::MAX as f64] {
        assert!(MaterialTextureStreamingSettings::from_f64([bad, 1.0, 1.0, 8.0]).is_err());
    }
    for bad in [0.0, 1.5, 120.00000000001] {
        assert!(MaterialTextureStreamingSettings::from_f64([1.0, 1.0, 1.0, bad]).is_err());
    }
    let invalid = MaterialTextureStreamingSettings {
        texels_per_pixel: f32::NAN,
        ..defaults
    };
    assert!(invalid
        .validate_for_policy(MaterialTextureResidencyPolicy::Full, 1, 1)
        .is_err());
    assert!(serde_json::from_str::<MaterialTextureStreamingSettings>(r#"{"unknown":1}"#).is_err());
}
