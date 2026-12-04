//! 独立固定真值表；不读取反射/Shader来生成期望值。
use super::super::super::ComputeBufferKind;
pub(super) struct Case {
    pub name: &'static str,
    pub source: &'static str,
    pub expected: &'static [u32],
    pub wg_bytes: u64,
    pub input: Option<ComputeBufferKind>,
}
pub(super) const CASES: &[Case] = &[
    Case {
        name: "parallel",
        source: include_str!("fixtures/parallel.wgsl"),
        expected: &[
            1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 1, 0, 1, 0, 0, 0, 1, 1, 0,
            0, 1, 0, 1, 0, 0, 0, 1, 1, 0, 0,
        ],
        wg_bytes: 160,
        input: None,
    },
    Case {
        name: "bool_array17",
        source: include_str!("fixtures/bool_array17.wgsl"),
        expected: &[0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0],
        wg_bytes: 80,
        input: None,
    },
    Case {
        name: "bool_vec3",
        source: include_str!("fixtures/bool_vec3.wgsl"),
        expected: &[0, 1, 0, 0, 0, 1, 1, 0, 0],
        wg_bytes: 48,
        input: None,
    },
    Case {
        name: "bool_align",
        source: include_str!("fixtures/bool_align.wgsl"),
        expected: &[0, 0, 1, 1, 0, 1, 1, 1, 1, 0],
        wg_bytes: 80,
        input: None,
    },
    Case {
        name: "bool_size",
        source: include_str!("fixtures/bool_size.wgsl"),
        expected: &[0, 0, 1, 1, 0, 1, 1, 1, 1, 0],
        wg_bytes: 112,
        input: None,
    },
    Case {
        name: "nested_storage",
        source: include_str!("fixtures/nested_storage.wgsl"),
        expected: &[1040187392, 1069547520, 3224371200],
        wg_bytes: 0,
        input: Some(ComputeBufferKind::Storage),
    },
    Case {
        name: "nested_uniform",
        source: include_str!("fixtures/nested_uniform.wgsl"),
        expected: &[1040187392, 1069547520, 3224371200],
        wg_bytes: 0,
        input: Some(ComputeBufferKind::Uniform),
    },
];
pub(super) fn nested_input() -> Vec<u8> {
    // x@0/s.a@32/s.b@36；旧4/8错址读到不同的101/-101哨兵，整64B留档。
    [
        0.125f32, 101., -101., 3., 4., 5., 6., 7., 1.5, -2.75, 10., 11., 12., 13., 14., 15.,
    ]
    .into_iter()
    .flat_map(f32::to_le_bytes)
    .collect()
}
