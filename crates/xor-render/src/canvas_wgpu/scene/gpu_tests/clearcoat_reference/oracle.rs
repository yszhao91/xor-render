//! 解析NDF和Smith Lambda；刻意不采用生产cross/ratio稳定代数。
use std::f64::consts::PI;
pub(super) fn unit(value: [f64; 3]) -> [f64; 3] {
    let length = value.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(length > 0.0);
    value.map(|v| v / length)
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
pub(super) fn normal(pixel: Option<[u8; 4]>, scale: f32) -> [f64; 3] {
    pixel.map_or([0., 0., 1.], |pixel| {
        let value: [f64; 3] = std::array::from_fn(|i| f64::from(pixel[i]) * 2. / 255. - 1.);
        unit([
            value[0] * f64::from(scale),
            value[1] * f64::from(scale),
            value[2],
        ])
    })
}
pub(super) fn fresnel(normal: [f64; 3], view: [f64; 3]) -> f64 {
    let f0 = ((1.0_f64 - 1.5) / (1.0 + 1.5)).powi(2);
    f0 + (1. - f0) * (1. - dot(normal, view).abs().clamp(0., 1.)).powi(5)
}
/// 不含F的单次GGX×cosine；后由规范view Fresnel混合一次。
pub(super) fn lobe(n: [f64; 3], v: [f64; 3], l: [f64; 3], r: f64) -> f64 {
    let nv = dot(n, v).clamp(0., 1.);
    let nl = dot(n, l).clamp(0., 1.);
    if nv == 0. || nl == 0. {
        return 0.;
    }
    let h = unit(std::array::from_fn(|i| v[i] + l[i]));
    let nh = dot(n, h).clamp(0., 1.);
    let a2 = r.powi(4);
    let d = a2 / (PI * (1. - nh * nh + a2 * nh * nh).powi(2));
    let lambda = |cosine: f64| ((1. + a2 * (1. / cosine.powi(2) - 1.)).sqrt() - 1.) / 2.;
    let g = 1. / (1. + lambda(nv) + lambda(nl));
    d * g / (4. * nv)
}
pub(super) fn base(n: [f64; 3], v: [f64; 3], l: [f64; 3]) -> [f64; 3] {
    let nl = dot(n, l).clamp(0., 1.);
    if nl == 0. || dot(n, v) <= 0. {
        return [0.; 3];
    }
    let h = unit(std::array::from_fn(|i| v[i] + l[i]));
    let vh = dot(v, h).clamp(0., 1.);
    let metal = f64::from(0.35_f32);
    let specular = lobe(n, v, l, f64::from(0.55_f32));
    [0.25_f32, 0.5, 0.75].map(|b| {
        let base = f64::from(b);
        let f0 = 0.04 * (1. - metal) + base * metal;
        let f = f0 + (1. - f0) * (1. - vh).powi(5);
        (1. - f) * (1. - metal) * base * nl / PI + specular * f
    })
}
pub(super) fn expected(case: &super::fixture::Case) -> [f64; 3] {
    let v = [0., 0., 1.];
    let l = unit([f64::from(case.light[0]), 0., f64::from(case.light[2])]);
    let nb = normal(case.base_normal, 1.);
    let nc = normal(case.coat_normal, case.normal_scale);
    let factor = f64::from(case.factor) * if case.data { 64. / 255. } else { 1. };
    let roughness = (f64::from(case.roughness) * if case.data { 193. / 255. } else { 1. })
        .clamp(f64::from(0.04_f32), 1.);
    let weight = factor * fresnel(nc, v);
    let coat = lobe(nc, v, l, roughness);
    let base = base(nb, v, l);
    let radiance = [1.0_f32, 0.5, 0.25].map(f64::from);
    let emission = [0.125_f32, 0.25, 0.5].map(f64::from);
    std::array::from_fn(|i| {
        ((1. - weight) * (base[i] * radiance[i] + emission[i]) + weight * coat * radiance[i]) / 64.
    })
}
pub(super) fn half(bits: u16) -> f64 {
    let sign = if bits & 32768 == 0 { 1. } else { -1. };
    let fraction = f64::from(bits & 1023);
    let e = (bits >> 10) & 31;
    match e {
        0 => sign * fraction * 2_f64.powi(-24),
        31 => {
            if fraction == 0. {
                sign * f64::INFINITY
            } else {
                f64::NAN
            }
        }
        e => sign * (1. + fraction / 1024.) * 2_f64.powi(i32::from(e) - 15),
    }
}
pub(super) fn interval(value: f64) -> [f64; 2] {
    // f32光照计算界先于16F转换；随后仅相邻half，不按失败结果增加容差。
    let bound = 256. * f64::from(f32::EPSILON) * (value.abs() + 1. / 64.);
    let adjacent = |v: f64, upper: bool| {
        let mut lo = 0_u16;
        let mut hi = 0x7bff;
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if half(mid) <= v {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        half(if upper && half(lo) < v { lo + 1 } else { lo })
    };
    [
        adjacent((value - bound).max(0.), false),
        adjacent(value + bound, true),
    ]
}
