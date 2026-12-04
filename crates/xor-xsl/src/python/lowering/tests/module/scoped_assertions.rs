//! 创建期断言不依赖函数调用和运行时分支；诊断回到真实作者位置。
use super::*;

const VALID: &str = "WIDTH = 4\ndef unused() -> None:\n    if False:\n        assert WIDTH > 0\n@compute(workgroup_size=(1, 1, 1))\ndef main() -> None:\n    assert WIDTH == 4\n";

#[test]
fn shader_assertions_check_unused_functions_and_dead_branches_at_creation_time() {
    let shader = compile(VALID);
    assert_eq!(shader.source().matches("const_assert ").count(), 2);
    assert_eq!(shader.reflection().entries[0].name, "main");
    let invalid = VALID.replace("WIDTH > 0", "WIDTH < 0");
    let error =
        compile_python_module(&invalid, "着色/块内断言.xsl", &Default::default()).unwrap_err();
    assert_eq!((&*error.filename, error.line), ("着色/块内断言.xsl", 4));
    assert!(error.message.contains("const_assert"), "{error}");
}

#[test]
fn local_binding_and_override_do_not_capture_module_constants() {
    for shadow in [
        VALID.replace("unused()", "unused(WIDTH: i32)"),
        VALID.replace("if False:", "WIDTH = 3\n    if False:"),
    ] {
        reject(&shadow, "变量未定义");
    }
    let pipeline = VALID.replace("WIDTH = 4", "WIDTH: i32 = override(4, id=7)");
    reject(&pipeline, "override引用");
}
