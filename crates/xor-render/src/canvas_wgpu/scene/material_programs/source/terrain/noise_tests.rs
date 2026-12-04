//! 独立整数/f64数值Oracle及实际WGSL；跨格子边界必须连续，不以CPU sin模拟GPU。
#[path = "noise_tests/gpu.rs"]
mod gpu;

pub(super) fn hash(value: u32) -> u32 {
    let state = value.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}
fn corner(cell: [i32; 2]) -> f64 {
    f64::from(hash((cell[0] as u32).wrapping_add(hash(cell[1] as u32))) >> 8) / 16_777_216.
}
pub(super) fn oracle(point: [f32; 2]) -> f64 {
    let point = point.map(f64::from);
    let cell = point.map(|v| v.floor() as i32);
    let u = std::array::from_fn::<_, 2, _>(|i| {
        let f = point[i] - point[i].floor();
        f * f * (3. - 2. * f)
    });
    let mix = |a, b, t| a + (b - a) * t;
    mix(
        mix(corner(cell), corner([cell[0] + 1, cell[1]]), u[0]),
        mix(
            corner([cell[0], cell[1] + 1]),
            corner([cell[0] + 1, cell[1] + 1]),
            u[0],
        ),
        u[1],
    )
}
fn points() -> Vec<[f32; 2]> {
    let mut points = Vec::new();
    // 包含实际Main暗块越过的x=17与负坐标、多尺度格子边界；不是单一截图坐标特判。
    for x in [-1024., -17., -1., 0., 1., 17., 1024.] {
        for z in [-17.25, -0.01, 14.75] {
            for offset in [-0.0005, 0., 0.0005] {
                points.push([x + offset, z]);
            }
        }
    }
    points
}
#[test]
fn terrain_noise_integer_oracle_is_continuous_at_positive_and_negative_cell_edges() {
    for triple in points().as_chunks::<3>().0 {
        let values = triple.iter().map(|p| oracle(*p)).collect::<Vec<_>>();
        assert!(values.iter().all(|v| (0.0..1.0).contains(v)));
        assert!((values[0] - values[1]).abs() < 0.00001);
        assert!((values[2] - values[1]).abs() < 0.00001);
    }
    assert_ne!(
        corner([-17, 14]),
        corner([0, 14]),
        "负坐标不得被u32转换饱和到零"
    );
}

pub(super) fn source() -> String {
    let noise = xor_asset::terrain_substrate_shader_library();
    format!(
        "{noise}\n@group(0) @binding(0) var<storage,read> points:array<vec2<f32>>;\n@group(0) @binding(1) var<storage,read_write> results:array<f32>;\n@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3<u32>) {{ if id.x<arrayLength(&points) {{ results[id.x]=ag_noise(points[id.x]); }} }}"
    )
}
#[test]
fn terrain_noise_actual_wgsl_validates_with_integer_shared_corners() {
    let source = source();
    let module = wgpu::naga::front::wgsl::parse_str(&source).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
}
