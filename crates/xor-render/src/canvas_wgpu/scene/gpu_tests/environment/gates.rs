//! E36 实施前冻结的门禁；观察失败不得临时放大阈值。
pub(super) const CONSTANT_RELATIVE: f64 = 0.002;
pub(super) const ZERO_ABSOLUTE: f64 = 1.0 / 1_048_576.0;
pub(super) const ENERGY_RELATIVE: f64 = 0.02;
pub(super) const DIRECTION_ABSOLUTE: f64 = 0.01;
pub(super) const DIFFUSE_RELATIVE: f64 = 0.05;
pub(super) const DFG_ABSOLUTE: f64 = 0.04;
pub(super) const DFG_RMSE: f64 = 0.01;
pub(super) const FURNACE_ABSOLUTE: f64 = 0.02;

pub(super) fn relative(actual: f64, expected: f64) -> f64 {
    if expected == 0.0 {
        return if actual == 0.0 { 0.0 } else { f64::INFINITY };
    }
    (actual - expected).abs() / expected.abs()
}

pub(super) fn assert_energy(label: &str, actual: [f64; 3], expected: [f64; 3]) {
    for i in 0..3 {
        assert!(
            relative(actual[i], expected[i]) <= ENERGY_RELATIVE,
            "{label} axis={i} energy={actual:?} reference={expected:?}"
        );
    }
}

pub(super) fn assert_converged(label: &str, coarse: [f64; 3], fine: [f64; 3], gate: f64) {
    for i in 0..3 {
        assert!(
            relative(coarse[i], fine[i]) <= gate / 4.0,
            "{label} 独立参考尚未收敛 axis={i} coarse={coarse:?} fine={fine:?}"
        );
    }
}
