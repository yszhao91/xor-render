use super::*;

#[test]
fn triangle_surface_preserves_signed_height_and_rejects_outside_instead_of_clamping() {
    let source = HeightfieldPayload::from_heights(
        3,
        3,
        vec![-1., -1., -1., -1., 1., 1., -1., 1., 1.].into(),
        Default::default(),
    )
    .unwrap();
    let lower = source
        .surface_sample([2., 2., 2.], [-0.75, -0.75])
        .unwrap()
        .unwrap();
    // bilinear 会给 -1.75；fine 第一三角面在这一位置仍为 -2。
    assert_eq!(lower.height, -2.);
    assert_eq!(lower.geometric_normal, [0., 1., 0.]);
    let upper = source
        .surface_sample([2., 2., 2.], [-0.25, -0.25])
        .unwrap()
        .unwrap();
    assert_eq!(upper.height, 0.);
    assert!(upper.geometric_normal[1] > 0. && upper.geometric_normal[1] < 1.);
    assert_eq!(
        source
            .surface_sample([2.; 3], [1., 1.])
            .unwrap()
            .unwrap()
            .height,
        2.
    );
    assert!(source
        .surface_sample([2.; 3], [1.01, 0.])
        .unwrap()
        .is_none());
    assert!(source.surface_sample([2.; 3], [f32::NAN, 0.]).is_err());
    assert!(source.surface_sample([0., 2., 2.], [0.; 2]).is_err());
}
