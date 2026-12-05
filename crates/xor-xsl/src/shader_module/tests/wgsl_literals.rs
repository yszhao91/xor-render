//! 输出WGSL必须保持原IR有限值，不依赖后端对溢出十进制文本的宽松处理。
use super::*;

#[test]
fn wgsl_writer_preserves_both_f32_finite_extremes_exactly() {
    let program = compile(
        "const hi = bitcast<f32>(0x7f7fffffu); const lo = bitcast<f32>(0xff7fffffu); @compute @workgroup_size(1) fn main() { let value = vec2(hi, lo); }",
    );
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&program._module)
    .unwrap();
    let text = naga::back::wgsl::write_string(
        &program._module,
        &info,
        naga::back::wgsl::WriterFlags::EXPLICIT_TYPES,
    )
    .unwrap();
    assert!(text.contains("0x1.fffffep+127f"), "{text}");
    assert!(text.contains("-0x1.fffffep+127f"), "{text}");
    assert!(!text.contains("340282350000000000000000000000000000000f"));
    let roundtrip = compile(&text);
    let bits: Vec<_> = roundtrip
        ._module
        .global_expressions
        .iter()
        .filter_map(|(_, expression)| match expression {
            naga::Expression::Literal(naga::Literal::F32(value)) => Some(value.to_bits()),
            _ => None,
        })
        .collect();
    assert!(bits.contains(&f32::MAX.to_bits()));
    assert!(bits.contains(&(-f32::MAX).to_bits()));
}
