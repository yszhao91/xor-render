//! 独立作者四点分布的Jacobian黄金及binary16相邻量化，不读actual矩面构造expected。
use super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests) fn half(bits: u16) -> f64 {
    let sign = if bits & 32768 == 0 { 1. } else { -1. };
    let exponent = (bits >> 10) & 31;
    let fraction = f64::from(bits & 1023);
    match exponent {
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
pub(in crate::canvas_wgpu::scene::gpu_tests) fn pixels(bytes: &[u8]) -> Vec<[f64; 4]> {
    assert!(bytes.len().is_multiple_of(8));
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|p| std::array::from_fn(|i| half(u16::from_le_bytes([p[2 * i], p[2 * i + 1]]))))
        .collect()
}
fn rne(value: f64) -> f64 {
    if value == 0. {
        return value;
    }
    let step = 2_f64.powi((value.abs().log2().floor() as i32 - 10).max(-24));
    let position = value.abs() / step;
    let low = position.floor();
    let increment = position - low > 0.5 || (position - low == 0.5 && (low as u64 & 1) != 0);
    (low + f64::from(u8::from(increment))) * step * value.signum()
}
fn interval(value: f64) -> (f64, f64) {
    let mut low = 0_u16;
    let mut high = 0x3c00_u16;
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if half(mid) <= value {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    (
        half(low),
        half(if half(low) == value { low } else { low + 1 }),
    )
}
fn expected(scale: f32) -> f64 {
    let original_r = f64::from(0.04_f32);
    if scale == 0. {
        return original_r;
    }
    // 直接解码作者的四个(±31/255,±31/255,247/255)单位方向。
    // Mikk列为XY/+Z，旋转/镜像导数基在本平面仍正交，trace方差不依赖平面旋转。
    let x = 31_f64 / 255.;
    let z = 247_f64 / 255.;
    let length = (2. * x * x + z * z).sqrt();
    let mean_z = rne(z / length);
    let q_x = rne((x / length).powi(2));
    // 对称均值为Z；独立归一Jacobian在横向的导数是scale/mean_z。
    let angular = 2. * f64::from(scale).powi(2) * q_x / mean_z.powi(2);
    // 作者RGB mip独立量化为128,128,255，保持该中心而不是替换为统计m。
    let center_t = f64::from(scale) / 255.;
    let center_z = 1. / (1. + 2. * center_t * center_t).sqrt();
    let center_bias = 2. * (1. - center_z);
    let threshold = f64::from(0.2_f32);
    (original_r.powi(4) + (angular + center_bias).min(threshold * threshold))
        .min(1.)
        .powf(0.25)
}
pub(super) fn roughness(frame: &capture::Capture, scale: f32, label: &str) {
    let expected = expected(scale);
    // 独立有界四点远离退化，64EPS覆盖f32采样/归一/矩阵运算；half允许相邻RTE/RTZ值。
    let arithmetic = 64. * f64::from(f32::EPSILON);
    let low = interval((expected - arithmetic).max(0.)).0;
    let high = interval((expected + arithmetic).min(1.)).1;
    let pixels = pixels(&frame.normal);
    for y in 16..32 {
        for x in 16..32 {
            let observed = pixels[(y * EXTENT[0] + x) as usize][3];
            assert!(
                (low..=high).contains(&observed),
                "actual roughness[{x},{y}]={observed} != independent [{low},{high}], scale={scale}"
            );
        }
    }
    json(
        label,
        serde_json::json!({
        "source_rgba_four_points":[[112,112,251,255],[143,112,251,255],[112,143,251,255],[143,143,251,255]],
        "signed_scale":scale,"expected_r":expected,"half_interval":[low,high],
        "scope":"窄分布Jacobian及原RGB中心偏差的独立黄金，非GGX精确卷积"}),
    );
}
pub(super) fn same_normals(a: &capture::Capture, b: &capture::Capture) {
    for (a, b) in a
        .normal
        .as_chunks::<8>()
        .0
        .iter()
        .zip(b.normal.as_chunks::<8>().0)
    {
        assert_eq!(&a[..6], &b[..6], "统计只影响roughness，不改变作者法线");
    }
}
pub(super) fn high_reference(high: &capture::Capture) -> Vec<[f64; 4]> {
    assert_eq!(high.extent, EXTENT.map(|n| n * SCALE));
    let pixels = pixels(&high.hdr);
    (0..EXTENT[1])
        .flat_map(|y| (0..EXTENT[0]).map(move |x| (x, y)))
        .map(|(x, y)| {
            let mut sum = [0.; 4];
            for dy in 0..SCALE {
                for dx in 0..SCALE {
                    let sample =
                        pixels[((y * SCALE + dy) * high.extent[0] + x * SCALE + dx) as usize];
                    for (sum, value) in sum.iter_mut().zip(sample) {
                        *sum += value / f64::from(SCALE * SCALE);
                    }
                }
            }
            sum
        })
        .collect()
}
pub(super) fn error(actual: &[u8], reference: &[[f64; 4]]) -> f64 {
    pixels(actual)
        .iter()
        .zip(reference)
        .map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f64>())
        .sum::<f64>()
        / (reference.len() * 3) as f64
}
