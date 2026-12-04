//! 有限单次GGX白炉积分与解析黄金；仅证明规范参考数学，不冒充实际IBL/GPU品质。
use super::oracle;
use std::f64::consts::PI;
fn quadrature(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let mut x = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let derivative = loop {
                let mut previous = 1.;
                let mut value = x;
                for j in 2..=n {
                    let next =
                        ((2 * j - 1) as f64 * x * value - (j - 1) as f64 * previous) / j as f64;
                    previous = value;
                    value = next;
                }
                let derivative = n as f64 * (x * value - previous) / (x * x - 1.);
                let change = value / derivative;
                x -= change;
                if change.abs() < 1e-15 {
                    break derivative;
                }
            };
            ((x + 1.) / 2., 1. / ((1. - x * x) * derivative * derivative))
        })
        .collect()
}
fn integrated(roughness: f64, nv: f64, n: usize) -> f64 {
    let v = [(1. - nv * nv).sqrt(), 0., nv];
    let azimuths = n * 2;
    quadrature(n)
        .into_iter()
        .map(|(mu, weight)| {
            let radius = (1. - mu * mu).sqrt();
            let sum: f64 = (0..azimuths)
                .map(|i| {
                    let phi = (i as f64 + 0.5) * 2. * PI / azimuths as f64;
                    oracle::lobe(
                        [0., 0., 1.],
                        v,
                        [radius * phi.cos(), radius * phi.sin(), mu],
                        roughness,
                    )
                })
                .sum();
            weight * sum * 2. * PI / azimuths as f64
        })
        .sum()
}
#[test]
fn e75_independent_layer_reference_has_analytic_peak_and_bounded_finite_white_furnace() {
    let n = [0., 0., 1.];
    assert!((oracle::fresnel(n, n) - 0.04).abs() < 1e-15);
    for r in [0.04_f64, 0.3, 1.] {
        let peak = oracle::lobe(n, n, n, r);
        assert!((peak * 4. * PI * r.powi(4) - 1.).abs() < 1e-9);
    }
    let analytic = 1. - 2_f64.ln();
    assert!((integrated(1., 1., 64) - analytic).abs() < 1e-12);
    let mut observations = Vec::new();
    for roughness in [0.35, 0.5, 0.8, 1.] {
        for nv in [0.15, 0.5, 0.85, 1.] {
            // 掠射尖峰需要足够角分辨率；固定加密而不放宽原收敛门槛。
            let coarse = integrated(roughness, nv, 256);
            let fine = integrated(roughness, nv, 512);
            assert!(
                (coarse - fine).abs() < 0.001,
                "参考积分未收敛 r={roughness} nv={nv}: {coarse} / {fine}"
            );
            assert!(
                (0.0..=1.0).contains(&fine),
                "单次无F瓣的定向反射率应不超过1"
            );
            let weight = oracle::fresnel(n, [(1. - nv * nv).sqrt(), 0., nv]);
            let white = 1. - weight + weight * fine;
            assert!((0.0..=1.0).contains(&white));
            observations.push(serde_json::json!({"roughness":roughness,"NoV":nv,
                "coarse":coarse,"fine":fine,"coated_white":white}));
        }
    }
    eprintln!(
        "E75 独立数学有限白炉；非实际环境/GPU/完整画质：{}",
        serde_json::to_string(&observations).unwrap()
    );
}
