//! 创建阶段、特化阶段与动态值分开；直接通过公开 Native/Python 入口，不伪造 IR。
use crate::shader_module::*;
use std::sync::Arc;
const DECLARATIONS: &str = r#"
@id(1) override O:u32=0u;
@id(2) override N:u32=1u;
@group(0) @binding(0) var<storage,read_write> output:array<u32>;
fn make_value()->u32 {return output[0];}
"#;
fn native(extra: &str, body: &str) -> Result<Arc<CompiledShaderModule>, ShaderModuleDiagnostic> {
    let source =
        format!("{DECLARATIONS}\n{extra}\n@compute @workgroup_size(1) fn main(){{{body}}}");
    compile_shader_module(&source, "位域/阶段.wgsl", &Default::default())
}
fn values(offset: u32, count: u32) -> [ShaderModuleOverrideValue; 2] {
    [(1, offset), (2, count)].map(|(id, n)| ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(id),
        value: ShaderModuleScalarValue::U32(n),
    })
}
fn rejects_pipeline(extra: &str, body: &str) {
    let program = native(extra, body).unwrap();
    let error =
        specialize_shader_stage(&program, "main", &values(31, 2), Default::default()).unwrap_err();
    assert_eq!(
        error.kind,
        ShaderModuleDiagnosticKind::Validation,
        "{error}"
    );
    assert!(
        error.message.contains("offset") && error.message.contains("count"),
        "{error}"
    );
}
#[test]
fn native_runtime_operand_const_ranges_reject_at_creation_even_after_let_or_phony() {
    for body in [
        "output[0]=extractBits(make_value(),31u,2u);",
        "const C:u32=31u; let kept=C; output[0]=extractBits(make_value(),C,2u);",
        "const C:u32=31u; _=C; output[0]=extractBits(make_value(),C,2u);",
        "output[0]=insertBits(make_value(),1u,0xffffffffu,1u);",
    ] {
        let error = native("", body).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Parse, "{error}");
        assert!(
            error.message.contains("offset") && error.message.contains("count"),
            "{error}"
        );
    }
}
#[test]
fn native_override_ranges_preserve_direct_uses_after_names_and_mixed_local_consts() {
    for body in [
        "output[0]=extractBits(make_value(),O,N);",
        "_=O; output[0]=extractBits(make_value(),O,N);",
        "let kept=O; output[1]=kept; output[0]=extractBits(make_value(),O,N);",
        "const C:u32=31u; _=C; output[0]=extractBits(make_value(),C,N);",
        "const C:u32=31u; let kept=C; output[1]=kept; output[0]=extractBits(make_value(),C,N);",
        "output[0]=insertBits(make_value(),1u,O,N);",
    ] {
        rejects_pipeline("", body);
    }
}
#[test]
fn native_override_defaults_names_and_ids_share_the_same_range_gate() {
    let source = format!(
        "{} @compute @workgroup_size(1) fn main(){{output[0]=extractBits(make_value(),O,N);}}",
        DECLARATIONS
            .replace("O:u32=0u", "O:u32=31u")
            .replace("N:u32=1u", "N:u32=2u")
    );
    let program = compile_shader_module(&source, "默认越界.wgsl", &Default::default()).unwrap();
    assert!(specialize_shader_stage(&program, "main", &[], Default::default()).is_err());
    let program = native("", "output[0]=extractBits(make_value(),O,N);").unwrap();
    let names = [("O", 31), ("N", 2)].map(|(name, n)| ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Name(name.into()),
        value: ShaderModuleScalarValue::U32(n),
    });
    assert!(specialize_shader_stage(&program, "main", &names, Default::default()).is_err());
    for pair in [(32, 0), (0, 32)] {
        specialize_shader_stage(
            &program,
            "main",
            &values(pair.0, pair.1),
            Default::default(),
        )
        .unwrap();
    }
}
#[test]
fn native_let_aliases_shadow_and_function_arguments_remain_runtime_ranges() {
    for (extra, body) in [
        (
            "",
            "let kept=O; output[0]=extractBits(make_value(),kept,N);",
        ),
        (
            "",
            "let kept=O; _=kept; output[0]=extractBits(make_value(),kept,N);",
        ),
        (
            "",
            "let phony=O; output[0]=extractBits(make_value(),phony,N);",
        ),
        (
            "",
            "const C:u32=31u; let kept=C; output[0]=extractBits(make_value(),kept,2u); output[1]=N;",
        ),
        (
            "",
            "let O=31u; output[0]=extractBits(make_value(),O,2u); output[1]=N;",
        ),
        (
            "fn apply(v:u32,o:u32,n:u32)->u32{return extractBits(v,o,n);}",
            "output[0]=apply(make_value(),O,N);",
        ),
    ] {
        let program = native(extra, body).unwrap();
        specialize_shader_stage(&program, "main", &values(31, 2), Default::default()).unwrap();
    }
}
#[test]
fn specialization_named_select_cannot_taint_a_shared_constant_after_evaluation() {
    let program = native(
        "override CHOOSE:bool=false;",
        "const C:u32=1u; let kept=select(C,2u,CHOOSE); output[0]=kept; output[1]=C/N;",
    )
    .unwrap();
    let error =
        specialize_shader_stage(&program, "main", &values(0, 0), Default::default()).unwrap_err();
    assert_eq!(
        error.kind,
        ShaderModuleDiagnosticKind::Validation,
        "{error}"
    );
}
#[test]
fn python_typed_phase_survives_pure_constructors_arithmetic_and_keeps_locals_dynamic() {
    let header = "O:u32=override(u32(0),id=1)\nN:u32=override(u32(1),id=2)\noutput:array[u32]=storage(group=0,binding=0,access=\"read_write\")\n";
    for expression in ["O", "O+u32(0)", "u32(O)", "O//u32(1)"] {
        let source = format!(
            "{header}@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=extractBits(output[0],{expression},N)\n"
        );
        let program = super::cpu::compile(&source);
        assert!(
            specialize_shader_stage(&program, "main", &values(31, 2), Default::default()).is_err(),
            "{source}"
        );
    }
    let source = format!(
        "{header}@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    local=O\n    output[0]=extractBits(output[0],local,N)\n"
    );
    let program = super::cpu::compile(&source);
    specialize_shader_stage(&program, "main", &values(31, 2), Default::default()).unwrap();
}
