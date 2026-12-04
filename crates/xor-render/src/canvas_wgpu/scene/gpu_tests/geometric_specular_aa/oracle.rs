//! 独立f64作者插值、quad差分和binary16相邻值；不调用生产filter或其LUT。
use super::*;
pub(super) fn half(bits: u16) -> f64 {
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
pub(super) fn pixels(bytes: &[u8]) -> Vec<[f64; 4]> {
    assert!(bytes.len().is_multiple_of(8));
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|p| std::array::from_fn(|i| half(u16::from_le_bytes([p[2 * i], p[2 * i + 1]]))))
        .collect()
}
pub(super) fn downsample(high: &capture::Capture) -> Vec<[f64; 4]> {
    assert_eq!(high.extent, EXTENT.map(|v| v * SCALE));
    let pixels = pixels(&high.hdr);
    (0..EXTENT[1])
        .flat_map(|y| (0..EXTENT[0]).map(move |x| (x, y)))
        .map(|(x, y)| {
            let mut sum = [0.; 4];
            for dy in 0..SCALE {
                for dx in 0..SCALE {
                    let value =
                        pixels[((y * SCALE + dy) * high.extent[0] + x * SCALE + dx) as usize];
                    for (sum, value) in sum.iter_mut().zip(value) {
                        *sum += value / f64::from(SCALE * SCALE);
                    }
                }
            }
            sum
        })
        .collect()
}
pub(super) fn error(actual: &[u8], reference: &[[f64; 4]]) -> f64 {
    let pixels = pixels(actual);
    pixels
        .iter()
        .zip(reference)
        .map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f64>())
        .sum::<f64>()
        / (pixels.len() * 3) as f64
}
fn author_normal(x: f64, y: f64, phase: f32) -> [f64; 3] {
    // 这四个作者N的长度完全一致，GPU顶点单位化只引入一个公共因子；插值后再单位化消去它。
    let sx = (x / f64::from(EXTENT[0]) - 0.5) * f64::from(2.4_f32)
        - f64::from(phase * 2.4 / EXTENT[0] as f32);
    let sy = (0.5 - y / f64::from(EXTENT[1])) * f64::from(2.4_f32)
        - f64::from(phase * 2.4 / EXTENT[1] as f32);
    let n = [
        sx * f64::from(0.6_f32),
        sy * f64::from(0.6_f32),
        f64::from(0.28_f32.sqrt()),
    ];
    let length = n.iter().map(|v| v * v).sum::<f64>().sqrt();
    n.map(|v| v / length)
}
fn difference(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum()
}
fn filtered(r: f64, variance: f64, threshold: f64) -> f64 {
    let kernel = (2. * variance).min(threshold * threshold);
    if kernel == 0. {
        r
    } else {
        (r.powi(4) + kernel).min(1.).powf(0.25)
    }
}
fn adjacent_interval(value: f64) -> (f64, f64) {
    // 目标转换允许RTE/RTZ；只接受包围真实值的相邻binary16，不用任意相对容差。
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
pub(super) fn roughness(capture: &capture::Capture, phase: f32) {
    let actual = pixels(&capture.normal);
    let r = f64::from(0.04_f32);
    let mut raised = 0;
    for y in 8..40 {
        for x in 8..40 {
            let qx = f64::from(x / 2 * 2) + 0.5;
            let qy = f64::from(y / 2 * 2) + 0.5;
            let n = [
                [
                    author_normal(qx, qy, phase),
                    author_normal(qx + 1., qy, phase),
                ],
                [
                    author_normal(qx, qy + 1., phase),
                    author_normal(qx + 1., qy + 1., phase),
                ],
            ];
            // WGSL dpdx/dpdy允许coarse或fine：穷举同quad的两行/两列，不假定驱动选项。
            let expected: Vec<_> = (0..2)
                .flat_map(|row| (0..2).map(move |column| (row, column)))
                .map(|(row, column)| {
                    filtered(
                        r,
                        f64::from(0.15_f32)
                            * (difference(n[row][1], n[row][0])
                                + difference(n[1][column], n[0][column])),
                        f64::from(0.2_f32),
                    )
                })
                .collect();
            // 单位化、插值和差分的有限f32操作误差，远离退化；此界在half量化之前施加。
            let arithmetic_bound = 64. * f64::from(f32::EPSILON);
            let lo = adjacent_interval(
                expected.iter().copied().fold(f64::INFINITY, f64::min) - arithmetic_bound,
            )
            .0;
            let hi =
                adjacent_interval(expected.iter().copied().fold(0., f64::max) + arithmetic_bound).1;
            let observed = actual[(y * EXTENT[0] + x) as usize][3];
            assert!(
                (lo..=hi).contains(&observed),
                "实际roughness[{x},{y}]={observed}，独立quad/half范围[{lo},{hi}]"
            );
            raised += usize::from(observed > r);
        }
    }
    assert!(
        raised > 900,
        "必须真实写入有效过滤粗糙度，不能只改配置/诊断"
    );
}
#[test]
fn geometric_kernel_perceptual_domain_is_bounded_and_zero_is_exact() {
    assert_eq!(filtered(0.5, 0., 0.2), 0.5);
    assert_eq!(filtered(0.5, 0.15, 0.), 0.5);
    // 手写第四次方黄金：(.5^4+.25^2)^(1/4)=2^(-3/4)。
    assert!((filtered(0.5, 0.03125, 0.25) - 2_f64.powf(-0.75)).abs() < 1e-14);
    for r in [0.04, 0.1, 0.5, 1.] {
        for variance in [0., 1e-8, 0.1, 2.] {
            let value = filtered(r, variance, 0.2);
            assert!((r..=1.).contains(&value));
        }
    }
}
