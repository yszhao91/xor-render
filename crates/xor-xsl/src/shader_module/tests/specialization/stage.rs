//! IR准入和可选WGSL导出分开；原规范/类型/预算门不能依赖writer偶然成功。
use super::*;

#[test]
fn mutable_anonymous_atomic_results_are_admitted_without_wgsl_export() {
    for scalar in ["i32", "u32"] {
        let source = format!(
            r#"
@group(0) @binding(0) var<storage,read_write> cell:atomic<{scalar}>;
@group(0) @binding(1) var<storage,read_write> output_values:array<{scalar}>;
@compute @workgroup_size(1) fn main() {{
    var compared=atomicCompareExchangeWeak(&cell,{scalar}(4),{scalar}(7));
    var copied=compared;
    copied.old_value+={scalar}(1);
    compared.exchanged=false;
    output_values[0]=copied.old_value;
    output_values[1]={scalar}(compared.exchanged);
}}
"#
        );
        let program = compile(&source);
        let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
        assert_eq!(stage.entry(), "main");
        assert_eq!(stage.stage(), ShaderModuleStage::Compute);
        let ir = stage.naga29_module();
        assert!(
            ir.entry_points[0]
                .function
                .local_variables
                .iter()
                .any(|(_, v)| ir
                    .special_types
                    .predeclared_types
                    .values()
                    .any(|ty| *ty == v.ty))
        );
        assert!(
            stage.reflection().entries[0]
                .resources
                .iter()
                .any(|r| r.atomic)
        );
        assert!(ir.overrides.is_empty());
    }
}

#[test]
fn mutable_modf_frexp_and_anonymous_result_arrays_keep_real_ir_types() {
    let program = compile(
        r#"
@group(0) @binding(0) var<storage,read> inputs:array<f32>;
@group(0) @binding(1) var<storage,read_write> output_values:array<vec4<f32>>;
@compute @workgroup_size(1) fn main(){
    let v=vec2<f32>(inputs[0],inputs[1]);
    var fraction=modf(v);
    var exponent=frexp(v);
    var values=array(modf(v),modf(-v));
    fraction.fract+=vec2<f32>(0.25);
    exponent.exp+=vec2<i32>(1);
    values[1].whole+=vec2<f32>(1.0);
    output_values[0]=vec4<f32>(fraction.fract+fraction.whole,exponent.fract+vec2<f32>(exponent.exp));
    output_values[1]=vec4<f32>(values[0].whole,values[1].whole);
}
"#,
    );
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    assert_eq!(stage.reflection().entries[0].resources.len(), 2);
    assert!(
        stage.naga29_module().entry_points[0]
            .function
            .local_variables
            .iter()
            .any(|(_, v)| matches!(
                stage.naga29_module().types[v.ty].inner,
                naga::TypeInner::Array { .. }
            ))
    );
}

#[test]
fn defaults_explicit_same_values_and_portable_export_share_one_stage_identity() {
    let program = compile(SCALARS);
    let stage = specialize_shader_stage(&program, "kernel7", &[], Default::default()).unwrap();
    let explicit = specialize_shader_stage(
        &program,
        "kernel7",
        &[
            identified(7, ShaderModuleScalarValue::F32(0.5)),
            named("count", ShaderModuleScalarValue::U32(3)),
            named("signed_value", ShaderModuleScalarValue::I32(-2)),
            named("enabled", ShaderModuleScalarValue::Bool(true)),
        ],
        Default::default(),
    )
    .unwrap();
    assert_eq!(stage.digest(), explicit.digest());
    assert_eq!(stage.target(), explicit.target());
    let digest = stage.digest();
    assert_eq!(stage.into_wgsl().unwrap().digest(), digest);
    assert_eq!(explicit.into_wgsl().unwrap().digest(), digest);
}

#[test]
fn naga_effective_default_references_expressions_and_zero_values_are_canonical() {
    let program = compile(
        r#"
const BASE:u32=3u;
override first:u32=BASE+2u;
override second:u32=first+1u;
override zero:f32=f32();
@group(0) @binding(0) var<storage,read_write> output_values:array<u32>;
@compute @workgroup_size(1) fn main(){output_values[0]=first+second+u32(zero);}
"#,
    );
    let a = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let b = specialize_shader_stage(
        &program,
        "main",
        &[
            named("first", ShaderModuleScalarValue::U32(5)),
            named("second", ShaderModuleScalarValue::U32(6)),
            named("zero", ShaderModuleScalarValue::F32(0.0)),
        ],
        Default::default(),
    )
    .unwrap();
    assert_eq!(a.digest(), b.digest());
}

#[test]
fn raw_ir_and_exported_text_have_distinct_quota_checks_not_distinct_semantic_identities() {
    let program = compile("@compute @workgroup_size(1) fn main(){}");
    let limits = ShaderModuleLimits {
        max_source_bytes: program.source().len(),
        ..Default::default()
    };
    let stage = specialize_shader_stage(&program, "main", &[], limits).unwrap();
    let default = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    assert_eq!(stage.digest(), default.digest());
    assert_eq!(
        stage.into_wgsl().unwrap_err().kind,
        ShaderModuleDiagnosticKind::Budget
    );
    for limits in [
        ShaderModuleLimits {
            max_ir_items: 0,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_entry_points: 0,
            ..Default::default()
        },
    ] {
        assert_eq!(
            specialize_shader_stage(&program, "main", &[], limits)
                .unwrap_err()
                .kind,
            ShaderModuleDiagnosticKind::Budget
        );
    }
}

#[test]
fn private_test_mutation_cannot_make_the_stage_skip_real_target_uniformity_validation() {
    // 仅内部负控能改私有IR；公共API没有从外部IR构造可信Stage的后门。
    let program = compile(
        "@compute @workgroup_size(8) fn main(@builtin(workgroup_id) workgroup_index:vec3<u32>){if(workgroup_index.x==0u){workgroupBarrier();}}",
    );
    let mut program = Arc::try_unwrap(program).unwrap();
    program._module.entry_points[0].function.arguments[0].binding =
        Some(naga::Binding::BuiltIn(naga::BuiltIn::GlobalInvocationId));
    assert_eq!(
        specialize_shader_stage(&program, "main", &[], Default::default())
            .unwrap_err()
            .kind,
        ShaderModuleDiagnosticKind::Validation
    );
}

#[test]
fn native_f16_defaults_keep_the_real_target_and_do_not_allow_f32_override_aliasing() {
    let target =
        ShaderModuleTarget::from_naga29_bits(naga::valid::Capabilities::SHADER_FLOAT16.bits())
            .unwrap();
    let program=compile_shader_module("enable f16; override amount:f16=0.5h; @group(0) @binding(0) var<storage,read_write> output_values:array<f32>; @compute @workgroup_size(1) fn main(){output_values[0]=f32(amount);}","half-stage.wgsl",&ShaderModuleOptions{target,..Default::default()}).unwrap();
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    assert_eq!(stage.target(), target);
    assert_eq!(
        specialize_shader_stage(
            &program,
            "main",
            &[named("amount", ShaderModuleScalarValue::F32(0.5))],
            Default::default()
        )
        .unwrap_err()
        .kind,
        ShaderModuleDiagnosticKind::Validation
    );
}
