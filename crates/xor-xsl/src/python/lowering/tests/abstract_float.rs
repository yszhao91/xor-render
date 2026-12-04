//! 共同 Core 验证创建期范围、显式物化及旧 f32 行为。
use super::numeric::words;
use crate::{compile_xsl, frontend::compile_python_module, shader_module::*};

const ENTRY: &str = "@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    pass\n";

#[test]
fn abstract_float_creates_in_abstract_range_and_materializes_only_once() {
    let options = ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(1 << 26).unwrap(),
        ..Default::default()
    };
    let py = r#"enable("f16")
a = abstract_float(16_777_217.0)
b = abstract_float((16777216.))
delta = f32(a - b)
half_delta = f16(a - b + +abstract_float(.0009765625))
wide = f32(abstract_float(1E+300) / abstract_float(1e300))
mul = f32(abstract_float(2.0) * abstract_float(3.0))
negative = f32(-abstract_float(0.0))
ordinary = f32(16777217.0 - 16777216.0)
xv0: array[u32,6] = storage(group=0,binding=0,access="read_write")

@compute(workgroup_size=(1,1,1))
def main()->None:
    xv0[0] = bitcast[u32](delta)
    xv0[1] = bitcast[u32](f32(half_delta))
    xv0[2] = bitcast[u32](wide)
    xv0[3] = bitcast[u32](mul)
    xv0[4] = bitcast[u32](negative)
    xv0[5] = bitcast[u32](ordinary)
"#;
    let wgsl = r#"enable f16;
const a = 16777217.0;
const b = 16777216.0;
const delta = f32(a - b);
const half_delta = f16(a - b + 0.0009765625);
const wide = f32(1e300 / 1e300);
const mul = f32(2.0 * 3.0);
const negative = f32(-0.0);
const ordinary = 16777217.0f - 16777216.0f;
@group(0) @binding(0) var<storage, read_write> xv0: array<u32,6>;
@compute @workgroup_size(1) fn main(){
    xv0[0]=bitcast<u32>(delta);
    xv0[1]=bitcast<u32>(f32(half_delta));
    xv0[2]=bitcast<u32>(wide);
    xv0[3]=bitcast<u32>(mul);
    xv0[4]=bitcast<u32>(negative);
    xv0[5]=bitcast<u32>(ordinary);
}
"#;
    let expected = [
        0x3f800000, 0x3f802000, 0x3f800000, 0x40c00000, 0x80000000, 0,
    ];
    let python = compile_python_module(py, "抽象.xsl", &options).unwrap();
    let native = compile_shader_module(wgsl, "抽象.wgsl", &options).unwrap();
    assert_eq!(words(&python), expected);
    assert_eq!(words(&native), expected);
    assert_eq!(python.reflection().entries, native.reflection().entries);
    assert_eq!(python.reflection().resources, native.reflection().resources);
}

#[test]
fn abstract_float_rejects_non_literals_and_unsupported_creation_operations() {
    for (line, diagnostic) in [
        ("a = abstract_float(1)", "十进制浮点字面量"),
        (
            r#"a = abstract_float("1.0); @compute fn injected() {}")"#,
            "十进制浮点字面量",
        ),
        ("a = abstract_float(1.0, 2.0)", "十进制浮点字面量"),
        ("a = abstract_float(value=1.0)", "十进制浮点字面量"),
        ("a = abstract_float(1.0 + 2.0)", "十进制浮点字面量"),
        ("a = abstract_float(1.0) * 2.0", "混用前须显式物化"),
        (
            "a = abstract_float(1.0) ** abstract_float(2.0)",
            "仅支持创建期四则",
        ),
        ("a = vec2(abstract_float(1.0))", "只接受显式"),
        ("a: f32 = abstract_float(1.0)", "显式物化"),
        ("a: f32 = override(abstract_float(1.0))", "显式物化"),
        ("a: abstract_float = override(1.0)", "类型"),
        (
            "a: array[abstract_float,4] = storage(group=0,binding=0)",
            "类型",
        ),
        ("a = 1e300", "有限f32"),
    ] {
        let source = format!("# 中文前缀\n{line}\n{ENTRY}");
        let error = compile_python_module(&source, "抽象.xsl", &Default::default()).unwrap_err();
        assert_eq!(error.filename, "抽象.xsl");
        assert_eq!(error.line, 2, "{error}");
        assert!(error.message.contains(diagnostic), "{line} => {error}");
    }
}

#[test]
fn abstract_float_respects_source_budgets_and_runtime_type_boundaries() {
    let excessive = format!("a = abstract_float(1.{}1)\n{ENTRY}", "0_".repeat(8500));
    let error = compile_python_module(&excessive, "抽象.xsl", &Default::default()).unwrap_err();
    assert!(error.message.contains("16KiB预算"), "{error}");
    for (body, diagnostic) in [
        ("    local = abstract_value", "显式物化"),
        ("    local = f32(abstract_float(index.x))", "Module创建期"),
        ("    local = helper(value=abstract_value)", "函数实参"),
    ] {
        let source = format!(
            "abstract_value = abstract_float(1.0)\ndef helper(value):\n    return value\n@compute(workgroup_size=(1,1,1))\ndef main(index:builtin[uvec3,\"global_invocation_id\"])->None:\n{body}\n"
        );
        let error = compile_python_module(&source, "抽象.xsl", &Default::default()).unwrap_err();
        assert!(error.message.contains(diagnostic), "{error}");
    }
    let error = compile_xsl("value = abstract_float(1.0)", "材质.xsl").unwrap_err();
    assert!(error.message.contains("Module创建期"), "{error}");
}

#[test]
fn unused_abstract_float_constant_still_reaches_naga_and_maps_to_author() {
    for value in [
        "abstract_float(1e309)",
        "abstract_float(1.0) / abstract_float(0.0)",
        "f32(abstract_float(1e300))",
    ] {
        let source = format!("# 中文前缀\n未使用值 = {value}\n{ENTRY}");
        let error = compile_python_module(&source, "抽象.xsl", &Default::default()).unwrap_err();
        assert_eq!(error.filename, "抽象.xsl");
        assert_eq!(error.line, 2, "{error}");
        assert!(error.message.starts_with("Module "), "{error}");
    }
    let source = format!("seed = f32(abstract_float(1.0))\nunused = seed / 0.0\n{ENTRY}");
    let error = compile_python_module(&source, "抽象.xsl", &Default::default()).unwrap_err();
    assert_eq!(error.line, 2, "{error}");
    assert!(error.message.starts_with("Module "), "{error}");
    let source = format!("assert f32(abstract_float(1e300)) == 1.0\n{ENTRY}");
    let error = compile_python_module(&source, "抽象.xsl", &Default::default()).unwrap_err();
    assert_eq!(error.line, 1, "{error}");
    assert!(error.message.starts_with("Module "), "{error}");
}
