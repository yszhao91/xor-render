//! 真实预声明结果须经过特化writer→重新解析→统一验证，不能用内部类型名伪装合法WGSL。
use super::*;

#[test]
fn atomic_compare_exchange_let_results_reparse_for_both_integer_scalar_types() {
    for scalar in ["i32", "u32"] {
        let source = format!(
            r#"
@id(3) override expected:{scalar}={scalar}(4);
@group(0) @binding(0) var<storage,read_write> counters:array<atomic<{scalar}>>;
@group(0) @binding(1) var<storage,read_write> output_values:array<{scalar}>;
@compute @workgroup_size(1) fn main() {{
    let compared=atomicCompareExchangeWeak(&counters[0],expected,{scalar}(7));
    output_values[0]=compared.old_value;
    output_values[1]={scalar}(compared.exchanged);
}}
"#
        );
        let original = compile(&source);
        let specialized = specialize(&original, "main", &[]);
        assert_eq!(specialized.reflection().entries[0].name, "main");
        assert!(
            specialized.reflection().entries[0]
                .resources
                .iter()
                .any(|r| r.atomic)
        );
        assert!(specialized._module.overrides.is_empty());
        assert!(
            !specialized
                ._module
                .special_types
                .predeclared_types
                .is_empty()
        );
    }
}

#[test]
fn vector_modf_and_frexp_runtime_let_results_keep_real_predeclared_types() {
    let original = compile(
        r#"
@group(0) @binding(0) var<storage,read> inputs:array<f32>;
@group(0) @binding(1) var<storage,read_write> output_values:array<vec4<f32>>;
@compute @workgroup_size(1) fn main() {
    let value=vec2<f32>(inputs[0],inputs[1]);
    let fraction=modf(value);
    let exponent=frexp(value);
    output_values[0]=vec4<f32>(fraction.fract+fraction.whole,exponent.fract+vec2<f32>(exponent.exp));
}
"#,
    );
    let specialized = specialize(&original, "main", &[]);
    assert_eq!(specialized.reflection().entries[0].resources.len(), 2);
    assert_eq!(specialized._module.special_types.predeclared_types.len(), 2);
}

#[test]
fn predeclared_result_in_real_helper_keeps_author_entry_through_namespace_collision() {
    let original = compile(
        r#"
@group(0) @binding(0) var<storage,read_write> output_values:array<f32>;
fn main7(value:f32)->f32 {let parts=modf(value);return parts.fract+parts.whole;}
@compute @workgroup_size(1) fn main7_(){output_values[1]=main7(output_values[0]);}
"#,
    );
    let specialized = specialize(&original, "main7_", &[]);
    assert_eq!(specialized.reflection().entries[0].name, "main7_");
    assert!(!specialized._module.functions.is_empty());
    assert!(
        !specialized
            ._module
            .special_types
            .predeclared_types
            .is_empty()
    );
}
