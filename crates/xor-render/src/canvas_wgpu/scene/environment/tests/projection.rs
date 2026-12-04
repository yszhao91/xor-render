//! 独立f64球面几何与离散Lambert归一化合同；不模拟生产GPU通过或原HDR画质门禁。
use super::super::layout::{PROJECTION_SAMPLES, PROJECTION_SIZE};
use std::f64::consts::PI;

fn unit(vector: [f64; 3]) -> [f64; 3] {
    let length = dot(vector, vector).sqrt();
    vector.map(|axis| axis / length)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}

fn rectangle(lo: [f64; 2], hi: [f64; 2]) -> f64 {
    // 面积原函数在f64下独立积分；不复制生产f32三角形公式。
    let primitive = |s: f64, t: f64| (s * t).atan2((1.0 + s * s + t * t).sqrt());
    primitive(hi[0], hi[1]) - primitive(hi[0], lo[1]) - primitive(lo[0], hi[1])
        + primitive(lo[0], lo[1])
}

fn center(face: u32, s: f64, t: f64) -> [f64; 3] {
    unit(match face {
        0 => [1.0, -t, -s],
        1 => [-1.0, -t, s],
        2 => [s, 1.0, t],
        3 => [s, -1.0, -t],
        4 => [s, -t, 1.0],
        5 => [-s, -t, -1.0],
        _ => unreachable!(),
    })
}

fn cells() -> Vec<([f64; 3], f64)> {
    let mut cells = Vec::with_capacity(6 * 32 * 32);
    for face in 0..6 {
        for y in 0..32 {
            for x in 0..32 {
                let lo = [x, y].map(|v| 2.0 * f64::from(v) / 32.0 - 1.0);
                let hi = [x + 1, y + 1].map(|v| 2.0 * f64::from(v) / 32.0 - 1.0);
                cells.push((
                    center(face, (lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0),
                    rectangle(lo, hi),
                ));
            }
        }
    }
    cells
}

fn directions() -> Vec<[f64; 3]> {
    // 六轴、十二边、八角及两个近极点；仅共用测量位置，不更改GPU独立oracle。
    let mut normals = Vec::with_capacity(28);
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    normals.push(unit([f64::from(x), f64::from(y), f64::from(z)]));
                }
            }
        }
    }
    normals.extend([unit([0.01, 1.0, 0.03]), unit([-0.03, -1.0, 0.01])]);
    normals
}

fn weights(cells: &[([f64; 3], f64)], normal: [f64; 3]) -> Vec<f64> {
    cells
        .iter()
        .map(|(direction, omega)| omega * dot(normal, *direction).max(0.0))
        .collect()
}

#[test]
fn projection_has_exactly_6144_unit_directions_and_covers_the_sphere() {
    assert_eq!(PROJECTION_SIZE, 32);
    assert_eq!(PROJECTION_SAMPLES, 6 * 32 * 32);
    let cells = cells();
    assert_eq!(cells.len(), 6144);
    for (direction, omega) in &cells {
        assert!(*omega > 0.0 && omega.is_finite());
        assert!((dot(*direction, *direction) - 1.0).abs() < 2.0e-15);
    }
    let sphere: f64 = cells.iter().map(|(_, omega)| omega).sum();
    assert!((sphere - 4.0 * PI).abs() < 1.0e-12);
    for axis in 0..3 {
        let first_moment: f64 = cells
            .iter()
            .map(|(direction, omega)| direction[axis] * omega)
            .sum();
        assert!(first_moment.abs() < 5.0e-14);
    }
}

#[test]
fn independent_28_direction_scale_explains_the_need_for_constant_normalization() {
    let cells = cells();
    let normals = directions();
    assert_eq!(normals.len(), 28);
    let scales: Vec<_> = normals
        .into_iter()
        .map(|n| weights(&cells, n).iter().sum::<f64>() / PI)
        .collect();
    let minimum = scales.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = scales.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!((minimum - 0.999_833_848_821_626).abs() < 1.0e-12);
    assert!((maximum - 1.000_320_415_792_397).abs() < 1.0e-12);
    assert!(minimum < 1.0 && maximum > 1.0);
    // 只除连续π会让65504常量越过half有限上界的舍入中点；这不是GPU测量。
    assert!(65_504.0 * maximum > 65_520.0);
}

#[test]
fn discrete_lambert_normalization_preserves_zero_and_upper_bound_constants() {
    let cells = cells();
    for normal in directions() {
        let weights = weights(&cells, normal);
        let denominator: f64 = weights.iter().sum();
        assert!(denominator > 0.0 && denominator.is_finite());
        for constant in [0.0, 1.0, 2.0, 65_504.0] {
            let numerator: f64 = weights.iter().map(|weight| constant * weight).sum();
            let result = numerator / denominator;
            assert!(result.is_finite());
            assert!((result - constant).abs() <= constant.max(1.0) * 5.0e-14);
        }
    }
}
