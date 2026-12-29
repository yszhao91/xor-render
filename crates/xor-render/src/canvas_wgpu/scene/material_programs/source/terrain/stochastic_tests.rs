//! 原生产投影函数在负坐标格边、四方向和最粗 mip 接点的真实设备回归。
use super::noise_tests::hash;

#[path = "stochastic_tests/grazing.rs"]
mod grazing;
#[path = "stochastic_tests/grouped.rs"]
mod grouped;
#[path = "stochastic_tests/resident.rs"]
mod resident;

// 独立采样探针复用生产法线函数。即使入口只取一个槽，模块内的世界法线函数也需绑定。
fn terrain_prelude() -> String {
    let mut wgsl = xor_asset::terrain_substrate_shader_library();
    wgsl.push_str(include_str!("../../../shaders/stable_normal.wgsl"));
    wgsl.push_str("struct AuthorSurface { connected:u32, normal:vec3<f32> }\n");
    wgsl.push_str(include_str!("../terrain.wgsl"));
    wgsl.push_str(include_str!("stochastic.wgsl"));
    wgsl
}

fn source() -> String {
    let mut wgsl = terrain_prelude();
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
    if p.w >= 3.0 {
        // 另读细尺度分量，确认中尺度的叠加没有掩盖原层的尾部错误。
        let lod=ag_terrain_phase_lod(exp2(p.z),28.,5.);
        let margin=vec2<f32>(0.5*exp2(min(lod+1.,5.))/64.);
        let fine=ag_terrain_stochastic(normal_texture,normal_sampler,p.xy,
            vec2<f32>(0.),0.03125,margin,lod,true);
        results[id.x]=2.*fine[u32(p.w)-3u]-1.;
    } else {
        results[id.x] = n[u32(p.w)];
    }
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
    // 此点细层已平坦，八倍周期的格点位于 (-1,0)、(0,0)、(-1,1)。
    // 用已知三角形的重心权与定向常量纹素独立求解叠加结果，再校验远景收敛。
    let uv = world(-1.17, 0.7);
    let weights = [0.47_f32 / 8., 1. - 1.17 / 8., 0.7 / 8.].map(|v| v.powi(3));
    let normals = [
        rotated_normal(-1, 0),
        rotated_normal(0, 0),
        rotated_normal(-1, 1),
    ];
    let meso = std::array::from_fn::<_, 2, _>(|axis| {
        (0..3).map(|i| weights[i] * normals[i][axis]).sum::<f32>() / weights.iter().sum::<f32>()
    });
    let ramp = |v: f32| {
        let x = v.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    let levels = [3.9999_f32, 4., 4.0001, 5., 56_f32.log2(), 10.];
    for lod in levels {
        let major = lod.exp2();
        let w = 0.42 * ramp((major - 6.) / 36.) * (1. - ramp((major / 28. - 0.45) / 1.55));
        case(uv, lod, meso.map(|v| v * w), 1. + w * (nz - 1.));
    }
    for lod in levels {
        for (axis, value) in [0., 0., 1.].into_iter().enumerate() {
            points.push([uv[0], uv[1], lod, 3. + axis as f32]);
            expected.push(value);
        }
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
