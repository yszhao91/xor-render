//! 用构造的奇异值和正交基给出足迹 oracle，覆盖屏幕导数与纹理长轴均非对齐的情况。
use super::rotated_normal;

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// 常量、有方向的法线夹具只受各格点的方向与重心混合影响。
fn normal_x(uv: [f64; 2]) -> f64 {
    let u = uv[0] - uv[1] / 3.0f64.sqrt();
    let v = 2. * uv[1] / 3.0f64.sqrt();
    let (x, y) = (u.floor() as i32, v.floor() as i32);
    let (u, v) = (u - u.floor(), v - v.floor());
    let flipped = u + v > 1.;
    let i = i32::from(flipped);
    let corners = [(x + i, y + i), (x + 1, y), (x, y + 1)];
    let w = [
        (1. - u - v).abs(),
        if flipped { 1. - v } else { u },
        if flipped { 1. - u } else { v },
    ]
    .map(|x| x.powi(3));
    let x: f64 = corners
        .into_iter()
        .zip(w)
        .map(|((x, y), weight)| f64::from(rotated_normal(x, y)[0]) * weight)
        .sum();
    x / w.iter().sum::<f64>() * 0.5 + 0.5
}

#[test]
#[ignore = "真实GPU验证掠角的分级足迹与沿正确方向积分后的随机法线"]
fn grazing_footprint_and_directional_quadrature_match_rotated_oracle() {
    let shader = format!(
        "{}{}{}",
        xor_asset::terrain_substrate_shader_library(),
        include_str!("../stochastic.wgsl"),
        r#"
@group(0) @binding(0) var<storage,read> points:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> outputs:array<f32>;
@group(0) @binding(2) var tex:texture_2d<f32>;
@group(0) @binding(3) var smp:sampler;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let p=points[id.x];
    let shape=ag_terrain_filter(p.xy,p.zw,960.0);
    switch (id.x%4u) {
        case 0u: {outputs[id.x]=shape.footprint;}
        case 1u: {outputs[id.x]=shape.split2;}
        case 2u: {outputs[id.x]=shape.split4;}
        default: {outputs[id.x]=ag_terrain_filtered(tex,smp,vec2<f32>(-0.7,0.63),vec2<f32>(0.0),
            0.03125,vec2<f32>(0.015625),0.0,true,shape).x;}
    }
}"#
    );
    let mut points = Vec::new();
    let mut expected = Vec::new();
    for (major, minor) in [
        (0., 0.),
        (6., 5.),
        (30., 8.),
        (60., 10.),
        (120., 12.),
        (290., 20.),
        (620., 40.),
        (960., 140.),
        (1250., 20.),
        (2000., 100.),
    ] {
        for a in [0.0f64, 0.35, 1.48, 2.2] {
            let (s, c) = a.sin_cos();
            for screen in [0.0f64, 0.81, 1.4] {
                let (v, u) = screen.sin_cos();
                let dx = [c * major * u - s * minor * v, s * major * u + c * minor * v];
                let dy = [
                    -c * major * v - s * minor * u,
                    -s * major * v + c * minor * u,
                ];
                let raw = dx[0].hypot(dx[1]).max(dy[0].hypot(dy[1]));
                let aspect = major / f64::max(minor, 1e-6);
                let mut two = smooth(4., 8., aspect)
                    * smooth(1. / 64., 1. / 24., major / 960.)
                    * (1. - smooth(1. / 12., 1. / 6., minor / 960.));
                if raw >= 1280. {
                    two = 0.;
                }
                let four = two * smooth(9., 16., aspect) * smooth(1. / 12., 1. / 5., major / 1920.);
                let sub = (raw + two * (0.5 * major - raw) - 0.25 * major * four).max(minor);
                let mut samples = 0.;
                for outer in [-0.25, 0.25] {
                    for inner in [-0.125, 0.125] {
                        let offset = (outer * two + inner * four) * major / 960.;
                        samples += normal_x([-0.7 + c * offset, 0.63 + s * offset]);
                    }
                }
                for oracle in [sub, two, four, samples / 4.] {
                    points.push([dx[0], dx[1], dy[0], dy[1]].map(|x| x as f32));
                    expected.push(oracle as f32);
                }
            }
        }
    }
    let values = super::super::gpu_probe::read(shader, &points, true);
    for (i, (&actual, expected)) in values.iter().zip(expected).enumerate() {
        assert!(
            (actual - expected).abs() < 0.0004 * expected.abs().max(1.),
            "第{i}项，导数 {:?}，实际 {actual}，预期 {expected}",
            points[i]
        );
    }
}
