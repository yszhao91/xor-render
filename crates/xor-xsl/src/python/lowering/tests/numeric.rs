//! 仅新增34个原生入口；共同Core验证、独立整数oracle和真实Host验收分别记账。
mod constants;
mod consumers;
mod oracle;
mod overloads;
mod qualification;
mod stages;
mod unpacking;
use crate::{frontend::compile_python_module, shader_module::*};
use std::sync::Arc;
fn python(source: &str) -> Arc<CompiledShaderModule> {
    compile_python_module(source, "数值/作者.xsl", &options())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
}
fn native(source: &str) -> Arc<CompiledShaderModule> {
    compile_shader_module(source, "数值/独立.wgsl", &options())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
}
pub(super) fn words(program: &CompiledShaderModule) -> Vec<u32> {
    let stage = specialize_shader_stage(program, "main", &[], Default::default()).unwrap();
    specialized_words(&stage)
}
pub(super) fn specialized_words(stage: &SpecializedShaderStage) -> Vec<u32> {
    let ir = stage.naga29_module();
    let function = &ir.entry_points[0].function;
    let mut out = Vec::new();
    crate::shader_module::control_flow::visit(&function.body, |statement| {
        if let naga::Statement::Store { value, .. } = statement {
            let e = match function.expressions[*value] {
                naga::Expression::Constant(h) => &ir.global_expressions[ir.constants[h].init],
                _ => &function.expressions[*value],
            };
            out.push(match e {
                naga::Expression::Literal(naga::Literal::U32(v)) => *v,
                naga::Expression::Literal(naga::Literal::I32(v)) => *v as u32,
                naga::Expression::Literal(naga::Literal::F32(v)) => v.to_bits(),
                other => panic!("应是共同Naga求值后的Literal：{other:?}"),
            });
        }
    });
    out
}

/// 正控声明实际需要的一个Naga目标位；Module默认baseline0仍拒绝该能力，不自动all。
fn options() -> ShaderModuleOptions {
    ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(
            naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32.bits(),
        )
        .unwrap(),
        ..Default::default()
    }
}
