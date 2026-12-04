//! 独立binary16/高分辨率面积积分；不重写生产history采样和rejection答案。
use super::*;
pub(super) fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1. } else { -1. };
    let exponent = (bits >> 10) & 31;
    let mantissa = f64::from(bits & 1023);
    match exponent {
        0 => sign * mantissa * 2f64.powi(-24),
        31 => {
            if mantissa == 0. {
                sign * f64::INFINITY
            } else {
                f64::NAN
            }
        }
        e => sign * (1. + mantissa / 1024.) * 2f64.powi(i32::from(e) - 15),
    }
}
pub(super) fn pixels(bytes: &[u8]) -> Vec<[f64; 4]> {
    assert!(bytes.len().is_multiple_of(8));
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|p| std::array::from_fn(|i| half(u16::from_le_bytes([p[i * 2], p[i * 2 + 1]]))))
        .collect()
}
pub(super) fn finite(bytes: &[u8]) {
    assert!(!bytes.is_empty());
    assert!(
        pixels(bytes).iter().flatten().all(|v| v.is_finite()),
        "真实HDR必须全部有限"
    );
}
pub(super) fn downsample(reference: &capture::Capture) -> Vec<[f64; 4]> {
    assert_eq!(reference.extent, EXTENT.map(|v| v * SCALE));
    let source = pixels(&reference.current);
    let mut result = vec![[0.; 4]; (EXTENT[0] * EXTENT[1]) as usize];
    for y in 0..EXTENT[1] {
        for x in 0..EXTENT[0] {
            let target = &mut result[(y * EXTENT[0] + x) as usize];
            for dy in 0..SCALE {
                for dx in 0..SCALE {
                    let value =
                        source[((y * SCALE + dy) * reference.extent[0] + x * SCALE + dx) as usize];
                    for (sum, v) in target.iter_mut().zip(value) {
                        *sum += v / f64::from(SCALE * SCALE);
                    }
                }
            }
        }
    }
    result
}
pub(super) fn error(bytes: &[u8], reference: &[[f64; 4]], rect: PhysicalCanvasRect) -> f64 {
    let actual = pixels(bytes);
    let mut sum = 0.;
    let mut count = 0;
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            let i = (y * EXTENT[0] + x) as usize;
            for (a, b) in actual[i][..3].iter().zip(&reference[i][..3]) {
                sum += (a - b).abs();
                count += 1;
            }
        }
    }
    sum / f64::from(count)
}
pub(super) fn rect_bytes(bytes: &[u8], rect: PhysicalCanvasRect, bpp: usize) -> Vec<u8> {
    (rect.y..rect.y + rect.height)
        .flat_map(|y| {
            let start = (y * EXTENT[0] + rect.x) as usize * bpp;
            bytes[start..start + rect.width as usize * bpp]
                .iter()
                .copied()
        })
        .collect()
}
pub(super) fn view_colors(capture: &capture::Capture, requests: &[RenderCanvasRequest]) {
    let colors = pixels(&capture.candidate);
    for request in requests {
        let mask = request.view_camera.unwrap().camera.cull_mask.bits();
        let rect = request.rect;
        let mut nonzero = 0;
        for y in rect.y + 4..rect.y + rect.height - 4 {
            for x in rect.x + 4..rect.x + rect.width - 4 {
                let p = colors[(y * EXTENT[0] + x) as usize];
                if p[0] + p[1] + p[2] == 0. {
                    continue;
                }
                nonzero += 1;
                assert!(
                    if mask == 1 {
                        p[0] > p[1] && p[1] > p[2]
                    } else {
                        p[2] > p[1] && p[1] > p[0]
                    },
                    "logical view颜色不得串入其他view"
                );
            }
        }
        assert!(nonzero > 100);
    }
}
