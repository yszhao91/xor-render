//! 四名使用baseline0及原公开Core/原words观察，不借旧half能力位掩资格。
mod casts;
mod exponents;
mod packed;
mod stages;
use super::numeric::words;
use crate::{frontend::compile_python_module, shader_module::*};
use std::sync::Arc;
fn native(source: &str) -> Arc<CompiledShaderModule> {
    let p = compile_shader_module(source, "四名/原生.wgsl", &Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"));
    assert_eq!(p.target().naga29_bits(), 0);
    p
}
fn python(source: &str) -> Arc<CompiledShaderModule> {
    let p = compile_python_module(source, "四名/作者.xsl", &Default::default())
        .unwrap_or_else(|e| panic!("{e}\n{source}"));
    assert_eq!(p.target().naga29_bits(), 0);
    p
}
fn native_output(declarations: &str, body: &str) -> String {
    format!(
        "{declarations} @group(0) @binding(1) var<storage,read_write> output:array<u32>; @compute @workgroup_size(1) fn main(){{{body}}}"
    )
}
fn python_output(declarations: &str, body: &str) -> String {
    format!(
        "{declarations}output:array[u32]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n{body}"
    )
}
fn signed_override(value: i32) -> ShaderModuleOverrideValue {
    ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::I32(value),
    }
}
