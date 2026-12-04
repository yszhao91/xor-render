//! 走公开多语言入口及共同Naga后端，不能仅检验生成字符串。
mod abstract_float;
mod abstract_vector;
mod bit_ops;
mod control;
mod derivatives;
mod f16;
mod four_numeric;
mod frame_inputs;
mod mask;
mod module;
mod numeric;
mod optics;
mod parameters;
mod resources;
mod standard;
mod types;
use crate::{CompiledMaterialProgram, compile_xsl};
use std::sync::Arc;
fn compile(source: &str) -> Arc<CompiledMaterialProgram> {
    let program = compile_xsl(source, "typed.xsl").unwrap_or_else(|e| panic!("{e}\n{source}"));
    assert!(program.as_graph().is_none());
    assert!(program.as_wgsl().is_some());
    program
}
fn reject(source: &str, expected: &str) {
    let error = compile_xsl(source, "typed.xsl").unwrap_err();
    assert!(error.message.contains(expected), "{error}");
    assert!(error.line > 0 && error.column > 0);
}
