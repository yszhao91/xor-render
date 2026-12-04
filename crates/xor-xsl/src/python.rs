//! Python语法前端；只生成本库不可变程序，不解释资产schema或调用GPU。
mod diagnostic;
mod identity;
mod language;
mod lowering;
mod parser;
mod standard;
use crate::{CompiledMaterialProgram, PythonFrontend, compile_with_frontend};
use std::sync::Arc;

/// 语言与冷源读取共用的源码容量上限。
pub const MAX_SOURCE_BYTES: usize = 65_536;
pub use diagnostic::XslDiagnostic;
pub use identity::compiler_fingerprint;
pub use language::{XslLanguage, source_language};
pub use standard::standard_functions;

pub(crate) fn lower_module(
    source: &str,
    filename: &str,
) -> Result<crate::frontend::LoweredShader, XslDiagnostic> {
    let suite = parser::parse(source, filename)?;
    lowering::lower(source, filename, &suite)
}

/// 同一AST parser/typed Compiler的通用入口，不执行Python或进入Surface后端。
pub(crate) fn lower_shader_module(
    source: &str,
    filename: &str,
) -> Result<crate::frontend::LoweredModule, XslDiagnostic> {
    let suite = parser::parse(source, filename)?;
    lowering::lower_executable(source, filename, &suite)
}

pub(crate) fn standard_source() -> &'static str {
    standard::SOURCE
}

/// Python AST产生有类型WGSL，再走共同Naga后端；不执行Python宿主代码。
/// 用户函数、结构化控制流和动态循环保留到GPU，不压成旧Graph或静态展开。
/// 数组/结构/向量按Shader值传递和复制，不提供Python对象身份或共享可变引用。
pub fn compile_python(
    source: &str,
    filename: &str,
) -> Result<Arc<CompiledMaterialProgram>, XslDiagnostic> {
    if source_language(source).map_err(|message| XslDiagnostic::at(source, filename, 0, message))?
        != XslLanguage::Python
    {
        return Err(XslDiagnostic::at(
            source,
            filename,
            0,
            "声明的XSL语言前端尚未接通；不会按Python误编译",
        ));
    }
    compile_with_frontend(&PythonFrontend, source, filename)
}

#[cfg(test)]
mod tests;
