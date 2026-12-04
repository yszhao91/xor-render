//! safe Arc共享与COW不突破唯一构造的验证边界；不得新增未验证发布入口。
use super::*;
use xor_asset::EnvironmentImportError;

#[test]
fn immutable_payload_arc_alias_cow_and_clone_preserve_trusted_source() {
    let input = support::payload(2, 1, vec![[0.25, 2.0, 10.0, 1.0]; 2]);
    let cloned = input.clone();
    let mut external = input.rgba32f_arc();
    assert!(std::sync::Arc::get_mut(&mut external).is_none());
    assert_eq!(cloned.rgba32f().as_ptr(), input.rgba32f().as_ptr());
    std::sync::Arc::make_mut(&mut external)[0][0] = f32::NAN;
    assert!(external[0][0].is_nan());
    assert_ne!(external.as_ptr(), input.rgba32f().as_ptr());
    assert_eq!(input.rgba32f()[0][0].to_bits(), 0.25_f32.to_bits());
    assert_eq!(
        EnvironmentPayload::from_rgba32f(2, 1, external, Default::default()).unwrap_err(),
        EnvironmentImportError::InvalidSample {
            pixel: 0,
            component: 0
        }
    );
    input.validate().unwrap();
    for asset in support::all_variants(&input) {
        assert_eq!(asset.rgba32f().as_ptr(), input.rgba32f().as_ptr());
        let other = asset.clone();
        assert_eq!(asset.rgba16f_le().as_ptr(), other.rgba16f_le().as_ptr());
    }
}

#[test]
fn first_constructor_rejects_invalid_values_with_original_first_coordinate() {
    let invalid = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -f32::from_bits(1),
        f32::from_bits(65504.0_f32.to_bits() + 1),
    ];
    for value in invalid {
        let pixels = vec![[1.0; 4], [1.0, value, f32::NAN, 1.0]];
        assert_eq!(
            EnvironmentPayload::from_rgba32f(2, 1, pixels.into(), Default::default()).unwrap_err(),
            EnvironmentImportError::InvalidSample {
                pixel: 1,
                component: 1
            },
        );
    }
    for alpha in [0.0, -0.0, 0.5, f32::from_bits(1.0_f32.to_bits() + 1)] {
        assert_eq!(
            EnvironmentPayload::from_rgba32f(
                2,
                1,
                vec![[1.0, 1.0, 1.0, alpha]; 2].into(),
                Default::default()
            )
            .unwrap_err(),
            EnvironmentImportError::InvalidSample {
                pixel: 0,
                component: 3
            },
        );
    }
    for (width, height, count) in [
        (0, 0, 0),
        (1, 1, 1),
        (2, 0, 0),
        (3, 1, 3),
        (2, 1, 1),
        (4098, 2049, 0),
    ] {
        assert!(EnvironmentPayload::from_rgba32f(
            width,
            height,
            vec![[1.0; 4]; count].into(),
            Default::default()
        )
        .is_err());
    }
}

#[test]
fn negative_zero_keeps_float_identity_half_sign_and_zero_counters() {
    let positive = support::components(&[0.0, 1.0, 2.0]);
    let negative = support::components(&[-0.0, 1.0, 2.0]);
    let a = support::all_variants(&positive);
    let b = support::all_variants(&negative);
    assert_ne!(a[0].content_id(), b[0].content_id());
    for asset in b {
        assert_eq!(&asset.rgba16f_le()[..2], &0x8000_u16.to_le_bytes());
        assert_eq!(asset.quantization().nonzero_rgb_samples, 2);
        assert_eq!(asset.quantization().underflow_rgb_samples, 0);
    }
}
