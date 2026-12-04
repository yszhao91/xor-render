use super::*;
use crate::Vec3;

fn close(actual: Vec3, expected: Vec3) {
    assert!(
        (actual - expected).length() < 0.0001,
        "{actual:?} != {expected:?}"
    );
}

#[test]
fn cubic_bezier_matches_independent_de_casteljau() {
    let points = [
        Vec3::new(-2., 3., 1.),
        Vec3::new(7., 2., -1.),
        Vec3::new(-4., 5., 6.),
        Vec3::new(1., -2., 4.),
    ];
    let curve = CurveSegment::new(CurveKind::CubicBezier, &points).unwrap();
    for step in 0..=32 {
        let t = step as f32 / 32.;
        let mut oracle = points;
        for degree in (1..4).rev() {
            for index in 0..degree {
                oracle[index] = oracle[index] * (1. - t) + oracle[index + 1] * t;
            }
        }
        close(curve.evaluate(t).unwrap(), oracle[0]);
    }
}

#[test]
fn catmull_rom_matches_basis_and_interpolates_middle_endpoints() {
    let p = [
        Vec3::new(-3., 2., 0.),
        Vec3::new(1., 5., 2.),
        Vec3::new(4., -1., 7.),
        Vec3::new(8., 3., -2.),
    ];
    let curve = CurveSegment::new(CurveKind::CatmullRomUniform, &p).unwrap();
    for step in 0..=32 {
        let t = step as f32 / 32.;
        let t2 = t * t;
        let t3 = t2 * t;
        let oracle = (p[1] * 2.
            + (p[2] - p[0]) * t
            + (p[0] * 2. - p[1] * 5. + p[2] * 4. - p[3]) * t2
            + (-p[0] + p[1] * 3. - p[2] * 3. + p[3]) * t3)
            * 0.5;
        close(curve.evaluate(t).unwrap(), oracle);
        close(
            rcmg_game::interpolation_extended::catmull_rom(p[0], p[1], p[2], p[3], t),
            oracle,
        );
    }
    assert_eq!(curve.evaluate(0.).unwrap(), p[1]);
    assert_eq!(curve.evaluate(1.).unwrap(), p[2]);
}

#[test]
fn hermite_linear_cases_and_boundaries_are_explicit() {
    let p0 = Vec3::new(-1., 4., 2.);
    let p1 = Vec3::new(2., 7., 5.);
    let tangent = p1 - p0;
    let linear = CurveSegment::new(CurveKind::Linear, &[p0, p1]).unwrap();
    let hermite = CurveSegment::new(CurveKind::CubicHermite, &[p0, tangent, p1, tangent]).unwrap();
    for t in [0., 0.125, 0.5, 0.9, 1.] {
        close(hermite.evaluate(t).unwrap(), linear.evaluate(t).unwrap());
    }
    assert!(hermite.sample(&[0., f32::NAN, 1.]).is_err());
    assert!(linear.evaluate(-0.1).is_err());
    assert!(linear.evaluate(1.1).is_err());
    assert!(linear.sample(&[]).is_err());
    assert!(CurveSegment::new(CurveKind::CubicBezier, &[p0, p1]).is_err());
    assert!(CurveSegment::new(CurveKind::Linear, &[p0, Vec3::new(f32::INFINITY, 0., 0.)]).is_err());
    let overflow = CurveSegment::new(
        CurveKind::Linear,
        &[Vec3::new(-f32::MAX, 0., 0.), Vec3::new(f32::MAX, 0., 0.)],
    )
    .unwrap();
    assert!(overflow.evaluate(0.5).is_err());
}
