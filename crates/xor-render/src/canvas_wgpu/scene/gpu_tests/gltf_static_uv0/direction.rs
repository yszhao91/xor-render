//! 稳定normal.scale真实FS；独立f64方程与明确轴方向，不改生产Shader或旧方向门槛。
use super::{fixture as f, *};
const CASES: [([f32; 3], f32); 10] = [
    ([0.5, 0.25, 0.75], 2.0),
    ([0.5, 0.25, 0.75], -2.0),
    ([0.5, 0.25, -0.75], 0.0),
    ([0.0, 0.0, -1.0], f32::MAX),
    ([0.0, 0.0, 1.0], -f32::MAX),
    ([0.0; 3], 6.0),
    ([0.5, 0.25, -0.75], f32::MAX),
    ([0.5, 0.25, -0.75], -f32::MAX),
    ([0.5, -0.25, 0.0], f32::MIN_POSITIVE),
    ([0.5, -0.25, 0.0], -f32::MIN_POSITIVE),
];
fn expected(raw: [f32; 3], scale: f32) -> [f64; 3] {
    // 这里没有复用production rescale/guard：f64直接乘后归一，MAX×unorm仍在f64域。
    let v = [
        f64::from(raw[0]) * f64::from(scale),
        f64::from(raw[1]) * f64::from(scale),
        f64::from(raw[2]),
    ];
    let length = v.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length == 0.0 {
        [0.0, 0.0, 1.0]
    } else {
        v.map(|v| v / length)
    }
}
pub(super) fn verify(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) {
    let vectors = CASES
        .iter()
        .map(|(raw, scale)| {
            format!(
                "vec4<f32>({})",
                raw.iter()
                    .chain(std::iter::once(scale))
                    .map(|v| format!("bitcast<f32>(0x{:08x}u)", v.to_bits()))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let source = format!(
        "\n@fragment fn e56_direction(@builtin(position) p:vec4<f32>)->@location(0) vec4<u32>{{\nlet values=array<vec4<f32>,10>({vectors});let v=values[u32(p.x)];return bitcast<vec4<u32>>(vec4<f32>(scaled_tangent_normal(v.xyz,v.w),1.0));\n}}"
    );
    let pipeline = probe::pipeline(renderer, context, source, "e56_direction");
    let s = &renderer.scene;
    let group = s
        .materials
        .as_ref()
        .unwrap()
        .bind_group(&s.mesh.batches[0].material_key);
    let words = probe::read(
        renderer,
        context,
        &pipeline,
        group,
        [10, 1],
        &format!("{label}-raw"),
    );
    let mut facts = Vec::new();
    let mut worst = 0.0f64;
    for ((raw, scale), actual) in CASES.into_iter().zip(words.as_chunks::<4>().0) {
        let values = actual.map(f32::from_bits);
        let oracle = expected(raw, scale);
        assert!(values.iter().all(|v| v.is_finite()));
        assert_eq!(values[3], 1.0);
        let error = (0..3)
            .map(|i| (f64::from(values[i]) - oracle[i]).abs())
            .fold(0.0, f64::max);
        worst = worst.max(error);
        facts.push(serde_json::json!({"raw":raw,"scale_bits":scale.to_bits(),"actual_bits":actual,"expected_f64":oracle,"max_component_error":error}));
    }
    f::json(
        label,
        serde_json::json!({"cases":facts,"actual_max_component_error":worst,
        "criterion":"existing direction contract absolute component error < 3e-6; independent f64 direct equation",
        "boundary":"finite scalar/unorm input; subnormal flush permitted by WGSL, no bitexact promise for arbitrary float direction"}),
    );
    assert!(
        worst < 0.000003,
        "实际signed normal.scale方向不能溢出、反号或退为错误fallback：{worst}"
    );
}
