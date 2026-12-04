//! 原正式noise WGSL实际设备读回，与独立f64Oracle及连续性约束比较。
use super::*;

#[test]
#[ignore = "实际GPU专项：同正式WGSL的正负格子边界连续性"]
fn actual_gpu_terrain_noise_matches_integer_oracle_and_has_no_cell_seams() {
    let points = points();
    let values = super::super::gpu_probe::read(source(), &points, false);
    for (point, value) in points.iter().zip(&values) {
        assert!(value.is_finite() && (0.0..1.0).contains(value));
        assert!(
            (f64::from(*value) - oracle(*point)).abs() < 0.000002,
            "{point:?}: {value}"
        );
    }
    for triple in values.as_chunks::<3>().0 {
        assert!((triple[0] - triple[1]).abs() < 0.00001);
        assert!((triple[2] - triple[1]).abs() < 0.00001);
    }
}
