//! 以负世界坐标、格界及近远足迹验真实反照率，复用已校验的CPU噪声约定。
use super::{gpu_probe, noise_tests};

#[test]
#[ignore = "两档世界反照率实际GPU及像素足迹过滤"]
fn actual_gpu_terrain_color_variation_tracks_metres_and_filters_to_mean() {
    let kernel = xor_asset::terrain_substrate_shader_library();
    let optics = include_str!("color_variation.wgsl");
    let program = format!(
        r#"
{kernel}
{optics}
@group(0) @binding(0) var<storage,read> points: array<vec4<f32>>;
@group(0) @binding(1) var<storage,read_write> result: array<f32>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
    let p=points[id.x];
    result[id.x]=ag_terrain_color_variation(vec3<f32>(0.4),p.xy,vec2<f32>(p.z,0.0),
        vec2<f32>(0.0,p.w),vec2<f32>(45.0,300.0),vec2<f32>(0.16,0.18)).x;
}}"#
    );
    let mut points = Vec::new();
    for position in [
        [-1818.8, -470.8],
        [-45.001, 51.0],
        [-44.999, 51.0],
        [0.0, 0.0],
        [300.0, 0.0],
    ] {
        for footprint in [0.1, 25.0, 60.0, 160.0, 300.0] {
            points.push([position[0], position[1], 0.1, footprint]);
        }
    }
    let output = gpu_probe::read(program, &points, false);
    for ([x, z, _, footprint], value) in points.iter().copied().zip(output) {
        let relative = |scale: f32| {
            let t = ((footprint / scale - 0.25) / 0.75).clamp(0.0, 1.0);
            f64::from(1.0 - t * t * (3.0 - 2.0 * t))
        };
        let meso = noise_tests::oracle([x / 45., z / 45.]) * 2. - 1.;
        let large = noise_tests::oracle([
            (0.8 * x - 0.6 * z) / 300. + 37.,
            (0.6 * x + 0.8 * z) / 300. + 91.,
        ]) * 2.
            - 1.;
        let expected =
            0.4 * (1. + 0.16 * relative(45.) * meso) * (1. + 0.18 * relative(300.) * large);
        assert!(
            (f64::from(value) - expected).abs() < 0.000005,
            "{x},{z} footprint={footprint}: {value} / {expected}"
        );
    }
}
