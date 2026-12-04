use super::*;
#[test]
fn e78_volume_metric_preserves_shear_mirror_and_rejects_unknown_before_upload() {
    let a = xor_asset::ModelVolumeTransform {
        baked_from_mesh: [[2., 0., 0.], [1., 3., 0.], [0., 1., 4.]],
    };
    let b = [
        [-2., 0., 0., 0.],
        [0., 0.5, 0., 0.],
        [0., 0., 3., 0.],
        [90000., 0., 0., 1.],
    ];
    let metric = GlassDraw::prepare(Some(a), b, true).unwrap();
    assert_eq!(std::mem::size_of::<GlassDraw>(), 64);
    assert_eq!(metric.flags, [1, 0, 0, 0]);
    let source = [0.7f64, -0.2, 0.4];
    let baked: [f64; 3] =
        std::array::from_fn(|r| (0..3).map(|c| a.baked_from_mesh[c][r] * source[c]).sum());
    let world: [f64; 3] =
        std::array::from_fn(|r| (0..3).map(|c| f64::from(b[c][r]) * baked[c]).sum());
    let restored: [f64; 3] = std::array::from_fn(|r| {
        (0..3)
            .map(|c| f64::from(metric.inverse[c][r]) * world[c])
            .sum()
    });
    for i in 0..3 {
        assert!((restored[i] - source[i]).abs() < 1e-7);
    }
    assert!(GlassDraw::prepare(None, b, true).is_err());
    assert!(GlassDraw::prepare(Some(a), [[0.; 4]; 4], true).is_err());
    assert_eq!(GlassDraw::prepare(None, b, false).unwrap().flags, [0; 4]);
    let close = xor_asset::ModelVolumeTransform {
        baked_from_mesh: [[1., 1., 0.], [1. + 1e-8, 1., 0.], [0., 0., 1.]],
    };
    assert!(close.validate().is_ok());
    assert!(
        GlassDraw::prepare(
            Some(close),
            [
                [1., 0., 0., 0.],
                [0., 1., 0., 0.],
                [0., 0., 1., 0.],
                [0., 0., 0., 1.]
            ],
            true
        )
        .is_err(),
        "真实f32缩窄后秩丢失必须上传前拒绝"
    );
}
