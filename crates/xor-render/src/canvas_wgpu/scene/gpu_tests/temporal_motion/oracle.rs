//! 独立二进制半浮点和作者平面投影公式；不调用生产VP或motion函数生成参考。
use super::*;

pub(super) fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from((bits >> 10) & 31);
    let mantissa = f64::from(bits & 1023);
    match exponent {
        0 => sign * mantissa * 2_f64.powi(-24),
        31 if mantissa == 0.0 => sign * f64::INFINITY,
        31 => f64::NAN,
        _ => sign * (1.0 + mantissa / 1024.0) * 2_f64.powi(exponent - 15),
    }
}
fn half_neighbors(value: f64) -> [f64; 2] {
    assert!(value.is_finite() && value.abs() <= half(0x7bff));
    if value < 0.0 {
        let [lower, upper] = half_neighbors(-value);
        return [-upper, -lower];
    }
    // 独立按IEEE binary16正值位序找包围值，不用生产转换或默认RTE编码器。
    let (mut lower, mut upper) = (0_u16, 0x7bff_u16);
    while lower < upper {
        let middle = lower.midpoint(upper);
        if half(middle) < value {
            lower = middle + 1;
        } else {
            upper = middle;
        }
    }
    let ceiling = half(lower);
    [
        if ceiling == value {
            ceiling
        } else {
            half(lower - 1)
        },
        ceiling,
    ]
}
pub(super) fn validity(capture: &capture::Capture, valid: bool) {
    let mut covered = 0;
    let mut background = 0;
    for index in 0..(EXTENT[0] * EXTENT[1]) as usize {
        let motion = capture.motion(index);
        assert!(motion.into_iter().all(f64::is_finite));
        let depth = capture.depth(index);
        assert!(depth.is_finite() && (0.0..=1.0).contains(&depth));
        if capture.id(index) == 0 {
            assert_eq!(motion, [0.0; 4], "天空/Blend/Mask孔洞不能伪造motion覆盖");
            background += 1;
        } else {
            covered += 1;
            assert_eq!(motion[3], 1.0);
            assert_eq!(motion[2], f64::from(u8::from(valid)));
            if !valid {
                assert_eq!(&motion[..2], &[0.0; 2]);
            }
            let id = &capture.lookup[capture.id(index) as usize];
            assert_ne!(id, "blend-excluded");
        }
    }
    assert!(covered > 64 && background > 64);
}
pub(super) fn displacement(
    capture: &capture::Capture,
    requests: &[RenderCanvasRequest],
    delta: [f64; 2],
) {
    validity(capture, true);
    let mut checked = 0;
    for metadata in &capture.metadata {
        let request = requests
            .iter()
            .find(|request| request.id == metadata.view_id)
            .unwrap();
        let camera = request.view_camera.unwrap().camera;
        let rect = metadata.rect;
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                let index = (y * EXTENT[0] + x) as usize;
                let token = capture.id(index);
                if token == 0 {
                    continue;
                }
                let source_z = match capture.lookup[token as usize].as_str() {
                    "front-original" => 0.0,
                    "back-original" => -1.0,
                    "back-secondary" => -1.5,
                    other => panic!("未知实际不透明来源{other}"),
                };
                let vertical = match camera.projection {
                    CanvasProjection::Orthographic { vertical_size, .. } => {
                        f64::from(vertical_size)
                    }
                    CanvasProjection::Perspective {
                        vertical_fov_degrees,
                        ..
                    } => {
                        2.0 * (f64::from(vertical_fov_degrees).to_radians() * 0.5).tan()
                            * (f64::from(camera.position[2]) - source_z)
                    }
                };
                // crop只保留原投影的像素区域，横向局部UV按actual宽缩放。
                let expected = [
                    delta[0] / (vertical * f64::from(rect.width) / f64::from(request.rect.height)),
                    -delta[1]
                        / (vertical * f64::from(rect.height) / f64::from(request.rect.height)),
                ];
                let actual = capture.motion(index);
                for axis in 0..2 {
                    if expected[axis] == 0.0 {
                        assert_eq!(actual[axis], 0.0, "同提交pose静止轴必须精确零速度");
                        continue;
                    }
                    // Vulkan1.3.280格式转换及WGSL15.7.6允许相邻上/下值，不能假定RTE半ULP。
                    // 保持原f32投影/差分roundoff，只将其区间映射到离散binary16包围值。
                    let roundoff = 16.0 * f64::from(f32::EPSILON) * (1.0 + expected[axis].abs());
                    let lower = half_neighbors(expected[axis] - roundoff)[0];
                    let upper = half_neighbors(expected[axis] + roundoff)[1];
                    assert!(
                        (lower..=upper).contains(&actual[axis]),
                        "{} [{x},{y}] axis{axis}: actual={}, expected={}, binary16 neighbors=[{lower},{upper}], float bound={roundoff}",
                        metadata.view_id,
                        actual[axis],
                        expected[axis]
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 64);
}
