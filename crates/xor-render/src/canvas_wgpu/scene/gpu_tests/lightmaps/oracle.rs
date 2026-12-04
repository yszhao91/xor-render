//! 独立f64 bilinear/Eπ/Fresnel；二进制精确quad/atlas/half源使过滤权重不依赖理想UNorm假设。
use super::super::target_budget::support::Capture;
use super::*;
fn neighbors(value: f64) -> (f64, f64) {
    let mut lo = 0u16;
    let mut hi = 0x7bffu16;
    while lo < hi {
        let m = lo + (hi - lo).div_ceil(2);
        if hdr_probe::half(m) <= value {
            lo = m;
        } else {
            hi = m - 1;
        }
    }
    let low = hdr_probe::half(lo);
    (
        low,
        if low == value {
            low
        } else {
            hdr_probe::half(lo + 1)
        },
    )
}
pub(super) fn verify(label: &str, c: &Capture) {
    let mut rows = Vec::new();
    for y in 24..40 {
        for x in 4..60 {
            // 原两个同mesh正交quad各宽1。atlas不是从生产参数读回当golden。
            let uv = (f64::from(x) + 0.5) / 64.;
            let t = (2. * uv - 0.5).clamp(0., 1.);
            let source: [f64; 3] =
                std::array::from_fn(|i| [8., 4., 2.][i] * (1. - t) + [2., 8., 4.][i] * t);
            // 正交view_direction严格朝+Z，N=(0,0,1)，原有限dielectric F=.04。
            let expected: [f64; 3] = std::array::from_fn(|i| {
                source[i] * [0.5, 0.25, 0.125][i] * (1. - f64::from(0.04f32)) / 64.
            });
            let actual = hdr_probe::pixel(&c.hdr, (y * 64 + x) as usize);
            let bounds = expected.map(|v| {
                // 此独立乘积最多四个f32乘加；16EPS余量不调整驱动/目标半转换常数。
                let e = 16. * f64::from(f32::EPSILON) * v.abs();
                (neighbors((v - e).max(0.)).0, neighbors(v + e).1)
            });
            rows.push(
                serde_json::json!({"xy":[x,y],"expected":expected,"bounds":bounds,"actual":actual}),
            );
        }
    }
    image::save(
        &format!("{label}-oracle"),
        "json",
        &serde_json::to_vec(&rows).unwrap(),
    );
    for row in &rows {
        let a = row["actual"].as_array().unwrap();
        let b = row["bounds"].as_array().unwrap();
        for i in 0..3 {
            let v = a[i].as_f64().unwrap();
            let lo = b[i][0].as_f64().unwrap();
            let hi = b[i][1].as_f64().unwrap();
            assert!(v >= lo && v <= hi, "{label} {row}");
        }
        assert_eq!(a[3].as_f64().unwrap(), 1.);
    }
    assert_ne!(
        &c.hdr[(32 * 64 + 16) * 8..(32 * 64 + 16) * 8 + 6],
        &c.hdr[(32 * 64 + 48) * 8..(32 * 64 + 48) * 8 + 6],
        "两atlas必须实际不同"
    );
}
