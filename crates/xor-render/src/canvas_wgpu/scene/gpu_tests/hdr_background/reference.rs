//! f64球坐标/相似三角形定义方向；独立FS只采原Cube，不调用生产相机或天空函数。
use super::super::scene_msaa::fixture::Capture;
use super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentTextureBinding;
mod probe;

pub(super) fn pixel(bytes: &[u8], x: u32, y: u32) -> [f64; 4] {
    let offset = ((y * fixture::EXTENT[0] + x) * 8) as usize;
    std::array::from_fn(|i| {
        let bits = u16::from_le_bytes([bytes[offset + i * 2], bytes[offset + i * 2 + 1]]);
        half(bits)
    })
}
fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = (bits >> 10) & 31;
    let fraction = bits & 1023;
    match exponent {
        0 => sign * f64::from(fraction) * 2.0_f64.powi(-24),
        31 if fraction == 0 => sign * f64::INFINITY,
        31 => f64::NAN,
        _ => sign * (1.0 + f64::from(fraction) / 1024.0) * 2.0_f64.powi(i32::from(exponent) - 15),
    }
}
fn ulp(value: f64) -> f64 {
    if value < 2.0_f64.powi(-14) {
        2.0_f64.powi(-24)
    } else {
        2.0_f64.powi(value.log2().floor() as i32 - 10)
    }
}

pub(super) fn verify(
    context: &Arc<GpuContext>,
    source: &EnvironmentTextureBinding,
    capture: &Capture,
    views: &[RenderCanvasRequest],
    yaw: f64,
    strength: f64,
    label: &str,
) {
    let mut queries = Vec::new();
    let mut positions = Vec::new();
    for (view_index, view) in views.iter().take(2).enumerate() {
        for [x, y] in [[0, 0], [7, 15], [15, 31], [2, 25], [13, 6]] {
            let direction = if view_index == 1 {
                // 正交Game作者forward=+X，各像素相同。
                [1.0, 0.0, 0.0]
            } else {
                let tangent = (60.0_f64.to_radians() / 2.0).tan();
                let ray = [
                    (2.0 * (f64::from(x) + 0.5) / 16.0 - 1.0) * 0.5 * tangent,
                    (1.0 - 2.0 * (f64::from(y) + 0.5) / 32.0) * tangent,
                    -1.0,
                ];
                let length = ray.into_iter().map(|n| n * n).sum::<f64>().sqrt();
                ray.map(|n| n / length)
            };
            let (sin, cos) = yaw.to_radians().sin_cos();
            queries.push([
                (cos * direction[0] - sin * direction[2]) as f32,
                direction[1] as f32,
                (sin * direction[0] + cos * direction[2]) as f32,
                strength as f32,
            ]);
            positions.push([view.rect.x + x, y]);
        }
    }
    let raw = probe::sample(context, source, &queries);
    super::super::image::save(
        &format!("{label}-independent-ray-reference"),
        "rgba16f",
        &raw,
    );
    super::super::image::save(&format!("{label}-independent-rays"), "json", &serde_json::to_vec_pretty(&serde_json::json!({"directions_and_strength":queries,"positions":positions,"source_capacity":source.lease.bytes(),"source_mips":source.texture.mip_level_count(),"algorithm":"f64 authored ray + inverse yaw; actual original Cube level0 FS; HDR storage 1/64","bound":"2 binary16 ULP, including reference sample rounding"})).unwrap());
    for (i, [x, y]) in positions.into_iter().enumerate() {
        let actual = pixel(&capture.hdr, x, y);
        for c in 0..3 {
            let expected = half(u16::from_le_bytes([
                raw[i * 8 + c * 2],
                raw[i * 8 + c * 2 + 1],
            ]));
            assert!(actual[c].is_finite() && actual[c] > 0.0);
            assert!(
                (actual[c] - expected).abs() <= 2.0 * ulp(expected),
                "{label} 像素{x}/{y}通道{c} actual={} expected={expected}",
                actual[c]
            );
        }
        assert_eq!(actual[3], 1.0);
    }
    // CAD只读clear，无HDR天空输入；与场景/游戏并排不能串色。
    let cad = &views[2];
    for y in 0..32 {
        for x in cad.rect.x..cad.rect.x + 16 {
            assert_eq!(
                pixel(&capture.hdr, x, y),
                [0.125 / 64.0, 0.25 / 64.0, 0.5 / 64.0, 1.0]
            );
        }
    }
    let game = pixel(&capture.hdr, 16, 0);
    for y in 0..32 {
        for x in 16..32 {
            assert_eq!(pixel(&capture.hdr, x, y), game);
        }
    }
}
pub(super) fn zero(capture: &Capture, views: &[RenderCanvasRequest]) {
    for view in &views[..2] {
        for y in 0..32 {
            for x in view.rect.x..view.rect.x + 16 {
                assert_eq!(pixel(&capture.hdr, x, y), [0.0, 0.0, 0.0, 1.0]);
            }
        }
    }
}
pub(super) fn clear(capture: &Capture, views: &[RenderCanvasRequest]) {
    for view in views {
        for y in 0..32 {
            for x in view.rect.x..view.rect.x + 16 {
                assert_eq!(
                    pixel(&capture.hdr, x, y),
                    [0.125 / 64.0, 0.25 / 64.0, 0.5 / 64.0, 1.0]
                );
            }
        }
    }
}
