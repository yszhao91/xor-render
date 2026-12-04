//! 独立f64参考：解析NDF及Smith Lambda，不复制生产Shader的分支代数。
use super::brdf_numerics::Case;

fn unit(v: [f32; 4]) -> [f64; 3] {
    super::tangent_probe::unit([f64::from(v[0]), f64::from(v[1]), f64::from(v[2])])
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}

pub(super) fn reference(case: &Case) -> [f64; 8] {
    let n = unit(case.normal);
    let v = unit(case.view);
    let l = unit(case.light);
    let nv = dot(n, v).clamp(0.0, 1.0);
    let nl = dot(n, l).clamp(0.0, 1.0);
    if nv == 0.0 || nl == 0.0 {
        return [0.0; 8];
    }
    let h = super::tangent_probe::unit(std::array::from_fn(|i| v[i] + l[i]));
    let nh = dot(n, h).clamp(0.0, 1.0);
    let vh = dot(v, h).clamp(0.0, 1.0);
    let a2 = f64::from(case.normal[3]).powi(4);
    let d = a2 / (std::f64::consts::PI * (1.0 - nh * nh + a2 * nh * nh).powi(2));
    let lambda = |cosine: f64| ((1.0 + a2 * (1.0 / cosine.powi(2) - 1.0)).sqrt() - 1.0) * 0.5;
    let g = 1.0 / (1.0 + lambda(nv) + lambda(nl));
    let visibility = g / (4.0 * nv * nl);
    let metal = f64::from(case.view[3]);
    let rgb: [f64; 3] = std::array::from_fn(|i| {
        // 按物理反射率定义约束作者/tint乘积，独立于生产GGX的代数实现。
        let base = f64::from(case.base[i]).clamp(0.0, 1.0);
        let f0 = 0.04 * (1.0 - metal) + base * metal;
        let fresnel = f0 + (1.0 - f0) * (1.0 - vh).powi(5);
        let diffuse = (1.0 - fresnel) * (1.0 - metal) * base / std::f64::consts::PI;
        (diffuse + d * visibility * fresnel) * nl * f64::from(case.radiance[i])
    });
    [
        d,
        visibility,
        visibility * nl,
        0.0,
        rgb[0],
        rgb[1],
        rgb[2],
        0.0,
    ]
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for r in [0.04, 0.05, 0.1, 0.3, 0.55, 1.0] {
        for metal in [0.0, 0.5, 1.0] {
            for (v, l) in [
                (0.0_f32, 0.0_f32),
                (0.001, -0.001),
                (0.6, -0.6),
                (1.5, -1.5),
                (0.2, 0.8),
                (1.56, -0.1),
                (0.2, 1.56),
            ] {
                cases.push(Case {
                    normal: [0.0, 0.0, 1.0, r],
                    view: [v.sin(), 0.0, v.cos(), metal],
                    light: [l.sin(), 0.0, l.cos(), 0.0],
                    base: [0.05, 0.6, 1.0, 0.0],
                    radiance: [1.0, 0.5, 2.0, 0.0],
                });
            }
        }
    }
    for (v, l) in [
        ([1.0, 0.0, 1.0e-20, 0.0], [-1.0, 0.0, 1.0e-20, 0.0]),
        ([0.0, 0.0, -1.0, 0.0], [0.0, 0.0, 1.0, 0.0]),
        ([0.0, 0.0, 1.0, 0.0], [0.0, 0.0, -1.0, 0.0]),
    ] {
        cases.push(Case {
            normal: [0.0, 0.0, 1.0, 0.04],
            view: v,
            light: l,
            base: [0.5; 4],
            radiance: [1.0; 4],
        });
    }
    // 有限高色值、负值和实例调色乘积均不能成为F0>1；辐射亮度仍允许HDR。
    for base in [[2.0, -0.5, 0.25], [3.0, 1.5, 0.5], [f32::MAX, 0.0, 1.0]] {
        for metal in [0.0, 0.5, 1.0] {
            for bounded in [false, true] {
                cases.push(Case {
                    normal: [0.0, 0.0, 1.0, 0.3],
                    view: [0.0, 0.0, 1.0, metal],
                    light: [0.0, 0.0, 1.0, 0.0],
                    base: [
                        if bounded {
                            base[0].clamp(0.0, 1.0)
                        } else {
                            base[0]
                        },
                        if bounded {
                            base[1].clamp(0.0, 1.0)
                        } else {
                            base[1]
                        },
                        if bounded {
                            base[2].clamp(0.0, 1.0)
                        } else {
                            base[2]
                        },
                        0.0,
                    ],
                    radiance: [64.0, 4.0, 8.0, 0.0],
                });
            }
        }
    }
    cases
}
