//! f64四原函数差是独立积分基准；f32三角形公式仅检查数值等价与正面积。
fn original_rectangle(lo: [f64; 2], hi: [f64; 2]) -> f64 {
    let f = |s: f64, t: f64| (s * t).atan2((1.0 + s * s + t * t).sqrt());
    f(hi[0], hi[1]) - f(lo[0], hi[1]) - f(hi[0], lo[1]) + f(lo[0], lo[1])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn triangle(a: [f32; 3], b: [f32; 3], c: [f32; 3], determinant: f32) -> f32 {
    let la = dot(a, a).sqrt();
    let lb = dot(b, b).sqrt();
    let lc = dot(c, c).sqrt();
    let denominator = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
    2.0 * determinant.atan2(denominator)
}

fn stable_rectangle(lo: [f32; 2], hi: [f32; 2]) -> f32 {
    let a = [lo[0], lo[1], 1.0];
    let b = [hi[0], lo[1], 1.0];
    let c = [hi[0], hi[1], 1.0];
    let d = [lo[0], hi[1], 1.0];
    let det = (hi[0] - lo[0]) * (hi[1] - lo[1]);
    triangle(a, b, c, det) + triangle(a, c, d, det)
}

#[test]
fn small_convert_subregions_remain_positive_and_match_f64_original_integral() {
    for size in [256_u32, 1024] {
        for pixel in [
            [0, 0],
            [size - 1, size - 1],
            [size / 2, size / 2],
            [0, size / 2],
        ] {
            let mut subarea = 0.0_f64;
            for y in 0..4 {
                for x in 0..4 {
                    let lo = [
                        2.0 * (pixel[0] as f32 + x as f32 * 0.25) / size as f32 - 1.0,
                        2.0 * (pixel[1] as f32 + y as f32 * 0.25) / size as f32 - 1.0,
                    ];
                    let hi = [
                        2.0 * (pixel[0] as f32 + (x + 1) as f32 * 0.25) / size as f32 - 1.0,
                        2.0 * (pixel[1] as f32 + (y + 1) as f32 * 0.25) / size as f32 - 1.0,
                    ];
                    let actual = stable_rectangle(lo, hi);
                    let expected = original_rectangle(lo.map(f64::from), hi.map(f64::from));
                    assert!(actual.is_finite() && actual > 0.0);
                    assert!((f64::from(actual) / expected - 1.0).abs() < 5.0e-6);
                    subarea += f64::from(actual);
                }
            }
            let lo = pixel.map(|p| 2.0 * f64::from(p) / f64::from(size) - 1.0);
            let hi = pixel.map(|p| 2.0 * f64::from(p + 1) / f64::from(size) - 1.0);
            assert!((subarea / original_rectangle(lo, hi) - 1.0).abs() < 5.0e-6);
        }
    }
}

#[test]
fn six_faces_sum_to_four_pi_at_default_and_maximum_source_cube() {
    for size in [256_u32, 1024] {
        let mut f32_face = 0.0_f64;
        let mut reference_face = 0.0_f64;
        for y in 0..size {
            for x in 0..size {
                let lo = [x, y].map(|p| 2.0 * p as f32 / size as f32 - 1.0);
                let hi = [x + 1, y + 1].map(|p| 2.0 * p as f32 / size as f32 - 1.0);
                let actual = stable_rectangle(lo, hi);
                assert!(actual > 0.0 && actual.is_finite());
                f32_face += f64::from(actual);
                reference_face += original_rectangle(lo.map(f64::from), hi.map(f64::from));
            }
        }
        let sphere = 4.0 * std::f64::consts::PI;
        assert!((reference_face * 6.0 - sphere).abs() < 1.0e-10);
        assert!((f32_face * 6.0 / sphere - 1.0).abs() < 2.0e-6);
    }
}
