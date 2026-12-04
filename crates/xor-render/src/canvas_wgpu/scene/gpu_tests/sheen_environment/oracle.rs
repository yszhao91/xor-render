//! f64独立有限积分；不是连续极窄峰/完整模型质量收敛结论。
use super::*;
fn half(bits: u16) -> f64 {
    f64::from(half::f16::from_bits(bits).to_f32())
}
fn pixel(raw: &[u8], index: usize) -> [f64; 4] {
    std::array::from_fn(|i| {
        half(u16::from_le_bytes([
            raw[index * 8 + i * 2],
            raw[index * 8 + i * 2 + 1],
        ]))
    })
}
// 正值half相邻两值覆盖合法RTE/RTZ；不猜测当前驱动转换模式。
fn interval(value: f64) -> [f64; 2] {
    let value = value.clamp(0.0, 65504.0);
    let mut lo = 0u16;
    let mut hi = 0x7bffu16;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if half(mid) <= value {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    [
        half(lo),
        half(if half(lo) == value {
            lo
        } else {
            (lo + 1).min(0x7bff)
        }),
    ]
}
pub(super) fn constant_cube(raw: &[u8], radiance: [f64; 3]) {
    assert_eq!(
        raw.len(),
        (0..8)
            .map(|m| (128usize >> m).pow(2) * 6 * 8)
            .sum::<usize>()
    );
    constant_values(raw, radiance);
}
pub(super) fn constant_source(raw: &[u8], size: u32, mips: u32, radiance: [f64; 3]) {
    assert_eq!(
        raw.len(),
        (0..mips)
            .map(|m| (size >> m).max(1).pow(2) as usize * 6 * 8)
            .sum::<usize>()
    );
    constant_values(raw, radiance);
}
fn constant_values(raw: &[u8], radiance: [f64; 3]) {
    for i in 0..raw.len() / 8 {
        let p = pixel(raw, i);
        for axis in 0..3 {
            // 常量源的归一卷积应恒定；只允许f32操作小界和最终相邻half表示。
            let delta = radiance[axis] * 64.0 * f64::from(f32::EPSILON);
            let lo = interval(radiance[axis] - delta)[0];
            let hi = interval(radiance[axis] + delta)[1];
            assert!(
                p[axis] >= lo && p[axis] <= hi,
                "Charlie常量[{i},{axis}] {} 不在[{lo},{hi}]",
                p[axis]
            );
        }
        assert_eq!(p[3], 1.0);
    }
}
fn lambda_helper(x: f64, a: f64) -> f64 {
    let q = (1.0 - a).powi(2);
    let mix = |lo: f64, hi: f64| lo + (hi - lo) * q;
    mix(21.5473, 25.3245) / (1.0 + mix(3.82987, 3.32435) * x.powf(mix(0.19823, 0.16801)))
        + mix(-1.97760, -1.27393) * x
        + mix(-4.32054, -4.85967)
}
fn lambda(x: f64, a: f64) -> f64 {
    if x < 0.5 {
        lambda_helper(x, a).exp()
    } else {
        (2.0 * lambda_helper(0.5, a) - lambda_helper(1.0 - x, a)).exp()
    }
}
fn energy_value(nv: f64, r: f64) -> f64 {
    let a = r.max(1e-6).powi(2);
    let view = [(1.0 - nv * nv).sqrt(), 0.0, nv];
    (0..1024u32)
        .map(|i| {
            let y = f64::from(i.reverse_bits()) / 4294967296.0;
            let phi = 2.0 * std::f64::consts::PI * f64::from(i) / 1024.0;
            let light = [y.sqrt() * phi.cos(), y.sqrt() * phi.sin(), (1.0 - y).sqrt()];
            let h = [view[0] + light[0], light[1], view[2] + light[2]];
            let nh = h[2] / h.iter().map(|v| v * v).sum::<f64>().sqrt();
            let d = (2.0 + 1.0 / a) * (1.0 - nh * nh).max(0.0).powf(0.5 / a)
                / (2.0 * std::f64::consts::PI);
            let visibility = (1.0
                / ((1.0 + lambda(nv, a) + lambda(light[2], a)) * 4.0 * nv * light[2]))
                .clamp(0.0, 1.0);
            std::f64::consts::PI * d * visibility
        })
        .sum::<f64>()
        / 1024.0
}
pub(super) fn energy(raw: &[u8]) {
    assert_eq!(raw.len(), 128 * 128 * 8);
    for i in 0..128 * 128 {
        let p = pixel(raw, i);
        assert!(p.iter().all(|v| v.is_finite()));
        assert!((0.0..=1.0).contains(&p[0]) && p[1] >= 0.0);
        assert_eq!([p[2], p[3]], [0.0, 1.0]);
        // .r必须表示.g的同一有界值，不能以夹值掩盖原积分事实。
        assert_eq!(p[0], p[1].clamp(0.0, 1.0));
    }
    let mut facts = Vec::new();
    for [x, y] in [
        [32, 32],
        [64, 32],
        [96, 32],
        [32, 64],
        [64, 64],
        [96, 64],
        [32, 96],
        [96, 96],
    ] {
        let nv = (x as f64 + 0.5) / 128.0;
        let r = (y as f64 + 0.5) / 128.0;
        let expected = energy_value(nv, r);
        let observed = pixel(raw, y * 128 + x);
        // 固定非奇异有限积分门：2^-10相对f32累计/函数精度包络，然后half相邻表示。
        // 这是预声明的离散数值门，不证明1024点对连续积分收敛，不据失败调整门槛。
        let delta = expected * 2.0_f64.powi(-10);
        let range = [interval(expected - delta)[0], interval(expected + delta)[1]];
        facts.push(serde_json::json!({"pixel":[x,y],"nv":nv,"roughness":r,
            "finite_f64":expected,"actual":observed,"half_range":range}));
    }
    image::save(
        "e80-charlie-independent-energy",
        "json",
        &serde_json::to_vec_pretty(&facts).unwrap(),
    );
    for row in facts {
        let actual = row["actual"][1].as_f64().unwrap();
        let range = row["half_range"].as_array().unwrap();
        assert!(
            actual >= range[0].as_f64().unwrap() && actual <= range[1].as_f64().unwrap(),
            "{row}"
        );
    }
}
