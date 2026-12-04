//! 原生产投影函数在负坐标格边、四方向和最粗 mip 接点的真实设备回归。
use super::noise_tests::hash;

#[path = "stochastic_tests/grazing.rs"]
mod grazing;
#[path = "stochastic_tests/grouped.rs"]
mod grouped;

fn source() -> String {
    let mut wgsl = xor_asset::terrain_substrate_shader_library();
    wgsl.push_str("struct AuthorSurface { connected:u32, normal:vec3<f32> }\n");
    wgsl.push_str(include_str!("../terrain.wgsl"));
    wgsl.push_str(include_str!("stochastic.wgsl"));
    wgsl.push_str(&super::function(1, true));
    wgsl.push_str(
        r#"
@group(0) @binding(0) var<storage,read> points: array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> results: array<f32>;
@group(0) @binding(2) var normal_texture: texture_2d<f32>;
@group(0) @binding(3) var normal_sampler: sampler;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let p = points[id.x];
    let d = exp2(p.z) / 28.0;
    let n = ag_terrain_1(vec3<f32>(p.xy,0.0),vec3<f32>(0.,0.,1.),
        vec3<f32>(d,0.,0.),vec3<f32>(0.,d,0.),vec3<f32>(1.,0.,0.),
        vec3<f32>(1.0),0.03125);
    results[id.x] = n[u32(p.w)];
}"#,
    );
    wgsl
}

fn rotated_normal(x: i32, y: i32) -> [f32; 2] {
    let turn = hash((x as u32).wrapping_add(hash(y as u32))) % 4;
    // 已知单 texel 的 XY 为 (0.6, -0.2)，直接列出被动旋转的独立期望。
    [[0.6, -0.2], [-0.2, -0.6], [-0.6, 0.2], [0.2, 0.6]][turn as usize]
}

fn world(u: f32, v: f32) -> [f32; 2] {
    [u + 0.5 * v, v * 3.0f32.sqrt() / 2.0]
}

#[test]
#[ignore = "真实 GPU：随机地表带方向的法线、共边相位与粗 mip 连续性"]
fn stochastic_terrain_gpu_signed_edges_inverse_normals_and_tail() {
    let mut points = Vec::new();
    let mut expected = Vec::new();
    let mut case = |p: [f32; 2], lod, xy: [f32; 2], z: f32| {
        let n = [xy[0], xy[1], z];
        let length = n.iter().map(|x| x * x).sum::<f32>().sqrt();
        for (axis, value) in n.into_iter().enumerate() {
            points.push([p[0], p[1], lod, axis as f32]);
            expected.push(value / length);
        }
    };
    let nz = 230.0 / 127.5 - 1.0;
    for x in -4..=4 {
        for y in -2..=2 {
            case(world(x as f32, y as f32), 0., rotated_normal(x, y), nz);
            // 斜共边只有两个邻点，两个三角形在边上的结果应相等。横跨边界两侧取样。
            let a = rotated_normal(x + 1, y);
            let b = rotated_normal(x, y + 1);
            let w = 0.3f32.powi(3) / (0.3f32.powi(3) + 0.7f32.powi(3));
            let xy = std::array::from_fn(|i| a[i] * w + b[i] * (1.0 - w));
            for step in [-0.0001, 0., 0.0001] {
                case(world(x as f32 + 0.3 + step, y as f32 + 0.7), 0., xy, nz);
            }
        }
    }
    for lod in [4.0 - 0.0001, 4.0, 4.0 + 0.0001, 5.0, 10.0] {
        case(world(-1.17, 0.7), lod, [0., 0.], 1.);
    }
    let actual = super::gpu_probe::read(source(), &points, true);
    for ((point, expected), actual) in points.iter().zip(expected).zip(actual) {
        assert!(
            (expected - actual).abs() < 0.001,
            "{point:?} 期望 {expected}，读回 {actual}"
        );
    }
}

#[test]
#[ignore = "真实GPU验证随机格足迹滤波保持近景且远景收敛"]
fn actual_gpu_terrain_phase_lod_is_continuous_and_near_detail_is_preserved() {
    let library = xor_asset::terrain_substrate_shader_library();
    let phase = include_str!("stochastic.wgsl");
    let code = format!(
        r#"
{library}
{phase}
@group(0) @binding(0) var<storage,read> points:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> outputs:array<f32>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3<u32>) {{
    let p=points[id.x]; outputs[id.x]=ag_terrain_phase_lod(p.x,p.y,p.z);
}}"#
    );
    let fractions = [
        0.0001,
        0.05,
        1. / 12. - 0.0001,
        1. / 12.,
        1. / 12. + 0.0001,
        0.16,
        0.22,
        1. / 3. - 0.0001,
        1. / 3.,
        1. / 3. + 0.0001,
        1.0,
    ];
    let mut points = Vec::new();
    for (span, maximum) in [
        (960.0_f32, 10.0_f32),
        (240.0, 8.0),
        (60.0, 6.0),
        (60.0, 0.0),
    ] {
        points.extend(fractions.map(|frac| [span * frac, span, maximum, 0.0]));
    }
    let values = super::gpu_probe::read(code, &points, false);
    for (p, value) in points.into_iter().zip(values) {
        let raw = p[0].max(1.).log2().clamp(0., p[2]);
        let t = ((p[0] / p[1] - 1. / 12.) * 4.).clamp(0., 1.);
        let expect = raw + (p[2] - raw) * t * t * (3. - 2. * t);
        assert!(
            (value - expect).abs() < 0.00001,
            "{p:?} expected {expect}, got {value}"
        );
    }
}
