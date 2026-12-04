//! Python原生模块走同一Naga核；GPU执行由独立Host验收负责。
mod creation_arrays;
mod creation_local_arrays;
mod memory;
mod positive;
mod predeclared;
mod rejection;
mod resources;
mod scoped_assertions;
mod structure_field_constants;
mod workgroup_size;
mod workgroup_uniform_load;
use crate::frontend::compile_python_module;
use crate::shader_module::{CompiledShaderModule, ShaderModuleOptions};
use std::sync::Arc;
const KERNEL: &str = include_str!("module/kernel.xsl");
fn compile(source: &str) -> Arc<CompiledShaderModule> {
    compile_python_module(source, "原生计算.xsl", &ShaderModuleOptions::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
}
fn reject(source: &str, expected: &str) {
    let error =
        compile_python_module(source, "原生计算.xsl", &ShaderModuleOptions::default()).unwrap_err();
    assert!(error.message.contains(expected), "{error}");
    assert!(error.line > 0 && error.column > 0);
}

#[test]
fn module_assert_evaluates_before_specialization_with_author_diagnostics() {
    let source = "# 定义期检查\nCOUNT = 2 * 3\nassert COUNT == 6\n@compute(workgroup_size=(1, 1, 1))\ndef main() -> None:\n    pass\n";
    assert_eq!(compile(source).reflection().entries[0].name, "main");
    let filename = "着色/检查.xsl";
    let fail = source.replace("== 6", "== 5");
    let error =
        compile_python_module(&fail, filename, &ShaderModuleOptions::default()).unwrap_err();
    assert_eq!((error.filename.as_str(), error.line), (filename, 3));
    assert!(error.message.contains("const_assert"), "{error}");

    reject(&source.replace("COUNT == 6", "COUNT"), "bool");
    reject(
        &source.replace("COUNT = 2 * 3", "COUNT: i32 = override(6)"),
        "定义期常量",
    );
    reject(
        &source.replace("COUNT == 6", "COUNT == 6, \"说明\""),
        "不接受运行时消息",
    );
}
