//! 独立f64 KHR Fresnel/相关Smith/Lambert：不使用生产稳定ratio/cross或Shader文字。
use std::f64::consts::PI;
#[derive(Clone, Copy, Debug)]
pub(super) struct Case {
    pub extended: bool,
    pub ior: f32,
    pub factor: f32,
    pub color: [f32; 3],
    pub metal: f32,
    pub textured: bool,
    pub coated: bool,
}
impl Default for Case {
    fn default() -> Self {
        Self {
            extended: true,
            ior: 1.5,
            factor: 1.,
            color: [1.; 3],
            metal: 0.35,
            textured: false,
            coated: false,
        }
    }
}
fn direction() -> ([f64; 3], [f64; 3]) {
    let l = [f64::from(0.4_f32), 0., 1.];
    let length = (l[0] * l[0] + 1.).sqrt();
    let l = l.map(|x| x / length);
    let h = [l[0], 0., 1. + l[2]];
    let length = (h[0] * h[0] + h[2] * h[2]).sqrt();
    (l, h.map(|x| x / length))
}
fn lobe(r: f64, nl: f64, nh: f64) -> f64 {
    let a2 = r.powi(4);
    let d = a2 / (PI * (1. - nh * nh + a2 * nh * nh).powi(2));
    let lambda = ((1. + a2 * (1. / nl.powi(2) - 1.)).sqrt() - 1.) / 2.;
    d / (4. * (1. + lambda))
}
pub(super) fn dielectric(case: Case, cos: f64) -> [f64; 3] {
    let weight = f64::from(case.factor) * if case.textured { 64. / 255. } else { 1. };
    let ior = f64::from(case.ior);
    let reflectance = if ior == 0. {
        1.
    } else {
        ((ior - 1.) / (ior + 1.)).powi(2)
    };
    std::array::from_fn(|c| {
        let color = f64::from(case.color[c]) * if case.textured && c == 0 { 0. } else { 1. };
        let f0 = (reflectance * color).min(1.) * weight;
        let f90 = if ior == 0. { f0 } else { weight };
        f0 + (f90 - f0) * (1. - cos).powi(5)
    })
}
pub(super) fn expected(case: Case) -> [f64; 3] {
    let (l, h) = direction();
    let metal = f64::from(case.metal);
    let base = [0.25, 0.5, 0.75];
    let s = (1. - h[2]).powi(5);
    let dielectric = dielectric(case, h[2]);
    let largest = dielectric.into_iter().fold(0., f64::max);
    let spec = lobe(f64::from(0.55_f32), l[2], h[2]);
    std::array::from_fn(|c| {
        let fm = base[c] + (1. - base[c]) * s;
        let f = if case.extended {
            dielectric[c] * (1. - metal) + fm * metal
        } else {
            let f0 = 0.04 * (1. - metal) + base[c] * metal;
            f0 + (1. - f0) * s
        };
        let diffuse =
            (1. - if case.extended { largest } else { f }) * (1. - metal) * base[c] * l[2] / PI;
        let base = diffuse + spec * f;
        let result = if case.coated {
            let coat = f64::from(0.4_f32) * 0.04;
            base * (1. - coat) + coat * lobe(f64::from(0.35_f32), l[2], h[2])
        } else {
            base
        };
        result * [1., 0.5, 0.25][c] / 64.
    })
}
pub(super) fn interval(value: f64) -> [f64; 2] {
    let bound = 256. * f64::from(f32::EPSILON) * (value.abs() + 1. / 64.);
    let half = super::super::normal_moments::oracle::half;
    let adjacent = |v: f64, upper: bool| {
        let mut lo = 0u16;
        let mut hi = 0x7bff;
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if half(mid) <= v {
                lo = mid
            } else {
                hi = mid - 1
            }
        }
        half(if upper && half(lo) < v { lo + 1 } else { lo })
    };
    [
        adjacent((value - bound).max(0.), false),
        adjacent(value + bound, true),
    ]
}
#[test]
fn e77_independent_specular_reference_preserves_zero_ior_and_metal() {
    let case = Case {
        ior: 0.,
        factor: 0.4,
        color: [0.2, 1.5, 0.5],
        ..Default::default()
    };
    assert_eq!(dielectric(case, 0.), dielectric(case, 1.));
    for ior in [0., 1., 1.33, 1.5, 2.42, f32::MAX] {
        for factor in [0., 0.5, 1.] {
            assert!(expected(Case {
                ior,
                factor,
                color: [1., 20., 0.],
                ..case
            })
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.));
        }
    }
    let old = expected(Case {
        extended: false,
        metal: 1.,
        ..Default::default()
    });
    let changed = expected(Case {
        ior: 0.,
        factor: 0.3,
        color: [3., 0., 10.],
        metal: 1.,
        ..Default::default()
    });
    assert_eq!(old, changed);
    let off = Case {
        factor: 0.,
        metal: 0.,
        ..Default::default()
    };
    let (l, _) = direction();
    let diffuse: [f64; 3] =
        std::array::from_fn(|c| [0.25, 0.5, 0.75][c] * l[2] / PI * [1., 0.5, 0.25][c] / 64.);
    assert_eq!(expected(off), diffuse);
}
