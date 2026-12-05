//! 独立f64数值积分oracle与正式WGSL数学段；不将CPU参考误称主图GPU完成。
#[path = "math_tests/gpu.rs"]
mod gpu;

fn cases() -> Vec<[f32; 8]> {
    // 第一vec4为两端Y/区间长/保留，第二vec4为消光/高度衰减/基高/保留。
    let mut rows = vec![];
    for (first, last, length) in [
        (-100., -100., 500.),
        (100., 100., 500.),
        (100., 100.001, 500.),
        (-50., 50., 1000.),
        (50., -50., 1000.),
        (0., 100., 1000.),
        (100., 0., 1000.),
        (-100., 100., 2000.),
        (1., 1.125, 100.),
        (100., 100.00001, 1000.),
    ] {
        for falloff in [0., 0.01] {
            rows.push([first, last, length, 0., 0.0005, falloff, 0., 0.]);
        }
    }
    rows.push([100., -100., 1000., 0., 0., 0.01, 0., 0.]);
    rows
}
fn oracle(row: [f32; 8]) -> f64 {
    let [first, last, length, _, density, k, base, _] = row.map(f64::from);
    // 分段只用于处理不连续导数；每段是独立复合Simpson积分，不调用解析phi/指数差商。
    let crossing = if first != last {
        (base - first) / (last - first)
    } else {
        0.
    };
    let split = if (0. ..1.).contains(&crossing) {
        crossing
    } else {
        1.
    };
    let integrate = |a: f64, b: f64| {
        if a == b {
            return 0.;
        }
        let n = 32768;
        let step = (b - a) / f64::from(n);
        let sample = |t: f64| density * (-k * (first + (last - first) * t - base).max(0.)).exp();
        let mut sum = sample(a) + sample(b);
        for i in 1..n {
            sum += sample(a + f64::from(i) * step) * if i % 2 == 0 { 2. } else { 4. };
        }
        sum * step / 3.
    };
    length * (integrate(0., split) + integrate(split, 1.))
}
fn source() -> String {
    let full = include_str!("../shaders/height_fog_math.wgsl");
    let math = full.split("fn fog_query(world:").next().unwrap();
    format!(
        r#"struct ProbeScene {{ fog_density_height:vec4<f32> }}
var<private> scene:ProbeScene;
{math}
struct Case {{ interval:vec4<f32>, parameters:vec4<f32> }}
@group(0) @binding(0) var<storage,read> cases:array<Case>;
@group(0) @binding(1) var<storage,read_write> results:array<f32>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3<u32>) {{
    if id.x<arrayLength(&cases) {{
        let value=cases[id.x];scene.fog_density_height=value.parameters;
        results[id.x]=fog_optical_depth(value.interval.x,value.interval.y,value.interval.z,value.parameters);
    }}
}}"#
    )
}
#[test]
fn height_fog_reference_reversal_homogeneous_and_horizontal_limits_are_defined() {
    for row in cases() {
        let value = oracle(row);
        assert!(value.is_finite() && value >= 0.);
        let mut reverse = row;
        reverse.swap(0, 1);
        assert!((value - oracle(reverse)).abs() <= 1e-10);
        if row[5] == 0. || row[0].max(row[1]) <= row[6] {
            assert!((value - f64::from(row[4]) * f64::from(row[2])).abs() <= 1e-10);
        }
        if row[0] == row[1] {
            let expected = f64::from(row[4])
                * f64::from(row[2])
                * (-f64::from(row[5]) * f64::from(row[0] - row[6]).max(0.)).exp();
            assert!((value - expected).abs() <= 1e-10);
        }
    }
}
#[test]
fn actual_height_fog_math_wgsl_validates_without_a_sampling_or_depth_binding() {
    let module = wgpu::naga::front::wgsl::parse_str(&source()).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    assert!(module.global_variables.iter().all(|(_, v)| {
        v.binding
            .as_ref()
            .is_none_or(|b| b.group == 0 && b.binding <= 1)
    }));
}
