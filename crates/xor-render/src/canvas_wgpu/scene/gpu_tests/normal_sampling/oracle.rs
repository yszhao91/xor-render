//! 独立f64：作者RGB双线性后signed scale、真正插值T/B，最后16单位方向的弦长平方。
use super::*;

fn unit(v: [f64; 3]) -> [f64; 3] {
    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    assert!(length.is_finite() && length > 0.);
    v.map(|x| x / length)
}

fn frame(u: f64, nonorthogonal: bool) -> [[f64; 3]; 3] {
    if !nonorthogonal {
        return [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    }
    let t = unit([f64::from(0.8_f32), f64::from(0.6_f32), 0.]);
    let h = 1. - 2. * u;
    [[t[0], t[1] * h, 0.], [-t[1], t[0] * h, 0.], [0., 0., 1.]]
}

fn mapped(raw: [f64; 3], basis: [[f64; 3]; 3], scale: f64) -> [f64; 3] {
    // f64独立直接归一，不调用生产stable_normalize/scaled_tangent_normal。
    let tangent = unit([raw[0] * scale, raw[1] * scale, raw[2]]);
    unit(std::array::from_fn(|i| {
        (0..3).map(|j| basis[j][i] * tangent[j]).sum()
    }))
}

fn source(channel_position: f64) -> f64 {
    // repeat的真实RGBA8重建，坐标从UV→texel center；权重均为精确1/4或3/4。
    let low = channel_position.floor() as i32;
    let weight = channel_position - f64::from(low);
    let value = |i: i32| if i.rem_euclid(2) == 0 { 112. } else { 143. };
    (value(low) * (1. - weight) + value(low + 1) * weight) * 2. / 255. - 1.
}

fn expected(
    x: u32,
    y: u32,
    scale: f32,
    nonorthogonal: bool,
    sampled: Option<&[[f64; 4]; 20]>,
) -> (f64, [f64; 3]) {
    let u = (f64::from(x) + 0.5) / 32.;
    let v = (f64::from(y) + 0.5) / 32.;
    let basis = frame(u, nonorthogonal);
    // 主Grad=2texel进入实际mip1，作者golden均为[128,128,255]；中心法线不被替换。
    let center = sampled.map_or([1. / 255., 1. / 255., 1.], |rgb| {
        std::array::from_fn(|i| 2. * rgb[4][i] - 1.)
    });
    let current = mapped(center, basis, f64::from(scale));
    let mut distance = 0.;
    for (iy, oy) in [-0.375, -0.125, 0.125, 0.375].into_iter().enumerate() {
        for (ix, ox) in [-0.375, -0.125, 0.125, 0.375].into_iter().enumerate() {
            // 子Grad=.5texel真正选择MAG linear；32/64与offset都是精确二进制。
            let ideal = [
                source((u + ox / 32.) * 64. - 0.5),
                source((v + oy / 32.) * 64. - 0.5),
                247. / 255.,
            ];
            // GPU过滤不保证理想f64精度。原BG读回只提供RGB输入，法线与r仍独立f64。
            // 本作者场每像素恰前进2texel，同周期相位，因此17个输入覆盖全部检查点。
            let raw = sampled.map_or(ideal, |rgb| {
                std::array::from_fn(|i| 2. * rgb[iy * 5 + ix][i] - 1.)
            });
            let normal = mapped(raw, basis, f64::from(scale));
            distance += (0..3)
                .map(|i| (normal[i] - current[i]).powi(2))
                .sum::<f64>()
                / 16.;
        }
    }
    let r = f64::from(0.04_f32);
    let threshold = f64::from(0.2_f32);
    let roughness = if distance == 0. {
        r
    } else {
        (r.powi(4) + distance.min(threshold * threshold))
            .min(1.)
            .powf(0.25)
    };
    (roughness, current)
}

fn neighbors(value: f64) -> (f64, f64) {
    let mut low = 0u16;
    let mut high = 0x3c00u16;
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if half::half(mid) <= value {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    (
        half::half(low),
        half::half(if half::half(low) == value {
            low
        } else {
            low + 1
        }),
    )
}

pub(super) fn verify(
    frame: &capture::Capture,
    sampled: &[[f64; 4]; 20],
    scale: f32,
    nonorthogonal: bool,
    label: &str,
) {
    assert_eq!(frame.extent, EXTENT);
    let pixels = half::pixels(&frame.normal);
    let mut expected_rows = Vec::new();
    for y in 8..24 {
        for x in 8..24 {
            let (expected, current) = expected(x, y, scale, nonorthogonal, Some(sampled));
            // 原64EPS不扩大；实际RGB输入隔离shader外过滤精度，随后独立T/B与核数学。
            // 此界覆盖f32插值/单位化/16求和/两sqrt，半目标仍仅相邻RTZ/RTE。
            let arithmetic = 64. * f64::from(f32::EPSILON);
            let interval = (
                neighbors((expected - arithmetic).max(0.)).0,
                neighbors((expected + arithmetic).min(1.)).1,
            );
            let actual = pixels[(y * 32 + x) as usize];
            expected_rows.push(serde_json::json!({"xy":[x,y],"roughness":expected,
                "normal":current,"half_interval":interval,"actual":actual}));
        }
    }
    // oracle原件也先存，任一失配不能只有panic没有独立数值。
    json(
        label,
        serde_json::json!({"scale":scale,"nonorthogonal_mikk":nonorthogonal,
        "source_base":"64x64 RGB 112/143 checker, B251; coarser RGB128/128/255",
        "main_grad_texels":2.,"sub_grad_texels":0.5,"expected":&expected_rows,
        "sampled_rgb_inputs":sampled,"input_domain":"actual original Material BG/Sampler RGB; independent f64 normal/roughness",
        "scope":"有限16tap实际采样/方向/roughness正确性，不是GGX品质或无限足迹积分"}),
    );
    for row in expected_rows {
        let expected = row["half_interval"].as_array().unwrap();
        let actual = row["actual"][3].as_f64().unwrap();
        assert!(
            (expected[0].as_f64().unwrap()..=expected[1].as_f64().unwrap()).contains(&actual),
            "独立足迹oracle roughness失配: {row}"
        );
        // 原中心方向另按half相邻值+明确f32算术界验证，避免r对但中心被替换。
        for axis in 0..3 {
            let n = row["normal"][axis].as_f64().unwrap();
            let observed = row["actual"][axis].as_f64().unwrap();
            let magnitude = n.abs();
            let interval = (
                neighbors((magnitude - 64. * f64::from(f32::EPSILON)).max(0.)).0,
                neighbors((magnitude + 64. * f64::from(f32::EPSILON)).min(1.)).1,
            );
            assert!(
                (interval.0..=interval.1).contains(&observed.abs()),
                "中心方向失配: {row}"
            );
            if n.abs() > 64. * f64::from(f32::EPSILON) {
                assert_eq!(n.is_sign_negative(), observed.is_sign_negative());
            }
        }
    }
}

pub(super) fn same_normals(a: &capture::Capture, b: &capture::Capture) {
    for (a, b) in a
        .normal
        .as_chunks::<8>()
        .0
        .iter()
        .zip(b.normal.as_chunks::<8>().0)
    {
        assert_eq!(&a[..6], &b[..6], "实际中心作者法线必须不变");
    }
}

#[test]
fn texture_footprint_reference_checks_midpoints_signed_scale_and_nonorthogonal_frame() {
    // 双线性1/4系数把±31/255变为±15.5/255；不是原texel单位m/Q的1/3经验式。
    assert!((source(0.25) + 15.5 / 255.).abs() < 1e-15);
    assert!((source(0.75) - 15.5 / 255.).abs() < 1e-15);
    let (r, normal) = expected(12, 13, 0., false, None);
    assert_eq!(r, f64::from(0.04_f32));
    assert_eq!(normal, [0., 0., 1.]);
    let (positive, _) = expected(12, 13, 2., false, None);
    let (negative, _) = expected(12, 13, -2., false, None);
    assert!((positive - negative).abs() < 1e-15);
    let basis = frame(0.25, true);
    let dot = (0..3).map(|i| basis[0][i] * basis[1][i]).sum::<f64>();
    assert!(dot.abs() > 0.3, "该黄金必须真覆盖非正交插值列");
    assert!(expected(8, 13, -2., true, None).0 > f64::from(0.04_f32));
}
