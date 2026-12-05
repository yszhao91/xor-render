//! digest从规范f32小端bits独立冻结；同half但不同源内容仍不得占用同源身份。
use super::*;
#[test]
fn canonical_hash_is_fixed_and_revision_does_not_change_content() {
    let values = [[0.25, 2.0, 10.0, 1.0], [1024.0, 0.0, 65504.0, 1.0]];
    let a = asset(1, values);
    let b = asset(2, values);
    let actual = a
        .content_id()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(
        actual,
        "ad452e2128e3afedb181919c79b3cbd610020f541d47300f6355116689fc6bad"
    );
    assert_eq!(a.content_id(), b.content_id());
    assert_ne!(a, b);
    assert_eq!(
        (a.width(), a.height(), a.namespace(), a.key()),
        (2, 1, "test-namespace", "sky")
    );
}
#[test]
fn same_identity_different_f32_content_is_rejected_in_both_snapshot_and_current_checks() {
    let a = asset(1, [[1.0, 1.0, 1.0, 1.0]; 2]);
    let b = asset(1, [[1.0 + f32::EPSILON, 1.0, 1.0, 1.0]; 2]);
    assert_eq!(a.rgba16f_le(), b.rgba16f_le());
    assert_ne!(a.content_id(), b.content_id());
    for (previous, next) in [
        (vec![a.clone()], vec![b.clone()]),
        (Vec::new(), vec![a.clone(), b.clone()]),
    ] {
        assert!(matches!(
            validate_environment_identities(&previous, &next),
            Err(EnvironmentAssetError::IdentityCollision { revision: 1, .. })
        ));
    }
    validate_environment_identities(std::slice::from_ref(&a), &[a.clone(), a.clone()]).unwrap();
    let newer = asset(2, [[2.0, 2.0, 2.0, 1.0]; 2]);
    validate_environment_identities(&[a], &[newer]).unwrap();
}
#[test]
fn cloning_is_zero_pixel_copy_and_external_key_cannot_publish_empty_identity() {
    let a = asset(1, [[0.25, 2.0, 10.0, 1.0]; 2]);
    let b = a.clone();
    assert!(std::ptr::eq(a.rgba32f().as_ptr(), b.rgba32f().as_ptr()));
    assert!(std::ptr::eq(
        a.rgba16f_le().as_ptr(),
        b.rgba16f_le().as_ptr()
    ));
    assert_eq!(a, b);
    let payload =
        EnvironmentPayload::from_rgba32f(2, 1, vec![[1.0; 4]; 2].into(), Default::default())
            .unwrap();
    assert!(matches!(
        RenderEnvironmentAsset::from_payload(" ", "sky", 1, payload),
        Err(EnvironmentAssetError::InvalidKey)
    ));
}
