use super::*;

#[test]
fn aliases_order_and_unused_values_do_not_make_duplicate_program_identities() {
    let program = compile(SCALARS);
    let a = specialize(
        &program,
        "kernel7",
        &[
            named("gain", ShaderModuleScalarValue::F32(0.75)),
            named("count", ShaderModuleScalarValue::U32(u32::MAX)),
            named("signed_value", ShaderModuleScalarValue::I32(i32::MIN)),
            named("enabled", ShaderModuleScalarValue::Bool(false)),
        ],
    );
    let b = specialize(
        &program,
        "kernel7",
        &[
            named("enabled", ShaderModuleScalarValue::Bool(false)),
            named("signed_value", ShaderModuleScalarValue::I32(i32::MIN)),
            named("count", ShaderModuleScalarValue::U32(u32::MAX)),
            identified(7, ShaderModuleScalarValue::F32(0.75)),
        ],
    );
    assert_eq!(a.digest(), b.digest());
    assert_eq!(a.source(), b.source());
    assert_ne!(a.digest(), program.digest());
    assert_eq!(program.source(), SCALARS);
    assert_eq!(a.reflection().entries[0].name, "kernel7");
    assert!(a.source().contains("fn kernel7("));
    assert!(a.reflection().overrides.is_empty());
    let roundtrip = compile(a.source());
    assert_eq!(a.reflection(), roundtrip.reflection());
    assert_eq!(compiler_fingerprint(), compiler_fingerprint());
}

#[test]
fn selecting_an_entry_discards_other_entries_missing_values_and_inactive_overrides() {
    let source = r#"
override active_gain:u32=3u;
@id(10) override other_gain:u32;
@group(0) @binding(0) var<storage,read_write> out_values:array<u32>;
@compute @workgroup_size(1) fn first() {out_values[0]=active_gain;}
@compute @workgroup_size(1) fn second() {out_values[0]=other_gain;}
"#;
    let program = compile(source);
    let a = specialize(&program, "first", &[]);
    let b = specialize(
        &program,
        "first",
        &[identified(10, ShaderModuleScalarValue::U32(99))],
    );
    assert_eq!(a.digest(), b.digest());
    assert_eq!(a.source(), b.source());
    assert_eq!(a.reflection().entries.len(), 1);
    assert_eq!(a.reflection().entries[0].name, "first");
    assert!(specialize_shader_module(&program, "second", &[], Default::default()).is_err());
}

#[test]
fn used_f32_negative_zero_is_preserved_in_emitted_ir_and_semantic_identity() {
    let source = "@id(7) override gain:f32=1.0; @group(0) @binding(0) var<storage,read_write> values:array<f32>; @compute @workgroup_size(1) fn main(){values[0]=gain;}";
    let program = compile(source);
    let positive = specialize(
        &program,
        "main",
        &[identified(7, ShaderModuleScalarValue::F32(0.0))],
    );
    let negative = specialize(
        &program,
        "main",
        &[identified(7, ShaderModuleScalarValue::F32(-0.0))],
    );
    assert_ne!(positive.digest(), negative.digest());
    for (program, bits) in [(positive, 0x00000000), (negative, 0x80000000)] {
        assert!(program._module.global_expressions.iter().any(|(_,expression)| {
            matches!(expression,naga::Expression::Literal(naga::Literal::F32(value)) if value.to_bits()==bits)
        }),"{}",program.source());
    }
}

#[test]
fn unicode_entry_and_tight_valid_quota_keep_author_name_and_identity() {
    let source = "@compute @workgroup_size(1) fn 计算7() {}";
    let program = compile(source);
    let first = specialize(&program, "计算7", &[]);
    assert_eq!(first.reflection().entries[0].name, "计算7");
    assert!(first.source().contains("fn 计算7("));
    let limits = ShaderModuleLimits {
        max_source_bytes: first.source().len().max(source.len()),
        ..Default::default()
    };
    let second = specialize_shader_module(&program, "计算7", &[], limits).unwrap();
    assert_eq!(first.digest(), second.digest());
}

#[test]
fn author_entry_is_not_shadowed_by_writer_sanitized_helpers_or_types() {
    for source in [
        "@group(0) @binding(0) var<storage,read_write> values:array<u32>; fn main7()->u32{return 9u;} @compute @workgroup_size(1) fn main7_(){values[0]=main7();}",
        "struct main7{value:u32} @group(0) @binding(0) var<storage,read_write> values:main7; @compute @workgroup_size(1) fn main7_(){values.value=9u;}",
    ] {
        let program = compile(source);
        let specialized = specialize(&program, "main7_", &[]);
        assert_eq!(specialized.reflection().entries[0].name, "main7_");
        assert_eq!(specialized.reflection().entries[0].resources.len(), 1);
        assert!(specialized.reflection().entries[0].resources[0].write);
        assert_eq!(
            compile(specialized.source()).reflection(),
            specialized.reflection()
        );
    }
}
