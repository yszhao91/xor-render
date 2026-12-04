//! 内置语言选择与可插拔前端都收敛到同一Naga/Shader合同，没有失败后换解释器的回退。
use super::{PythonFrontend, ShaderFrontend, source_map};
use crate::{CompiledMaterialProgram, XslDiagnostic, XslLanguage, native_wgsl};
use std::sync::Arc;

/// 编译.xsl；没有声明时Python。Rust/TS保留同一接口，未安装前端时明确诊断。
pub fn compile_xsl(
    source: &str,
    filename: &str,
) -> Result<Arc<CompiledMaterialProgram>, XslDiagnostic> {
    let language =
        crate::source_language(source).map_err(|e| XslDiagnostic::at(source, filename, 0, e))?;
    match language {
        XslLanguage::Python => compile_with_frontend(&PythonFrontend, source, filename),
        _ => Err(XslDiagnostic::at(
            source,
            filename,
            0,
            "声明的XSL前端尚未安装；Rust/TypeScript必须实现同一ShaderFrontend合同，不能按Python重解释",
        )),
    }
}

/// 显式编译器扩展入口。只替换语言前端；类型/阶段、来源预算、IR及材质后端不另开一套。
pub fn compile_with_frontend(
    frontend: &dyn ShaderFrontend,
    source: &str,
    filename: &str,
) -> Result<Arc<CompiledMaterialProgram>, XslDiagnostic> {
    if source.len() > crate::MAX_SOURCE_BYTES {
        return Err(XslDiagnostic::at(
            source,
            filename,
            0,
            "XSL作者源码超过64KiB",
        ));
    }
    let language =
        crate::source_language(source).map_err(|e| XslDiagnostic::at(source, filename, 0, e))?;
    if language != frontend.language() {
        return Err(XslDiagnostic::at(
            source,
            filename,
            0,
            "前端语言与作者声明不同",
        ));
    }
    let lowered = frontend.lower(source, filename)?;
    source_map::validate(&lowered.wgsl, &lowered.origins, source, filename)?;
    let options = native_wgsl::NativeWgslOptions {
        interface: lowered.interface.clone(),
        ..Default::default()
    };
    let program = native_wgsl::compile(&lowered.wgsl, filename, &options)
        .map_err(|d| source_map::remap(&lowered, source, filename, d))?;
    Ok(Arc::new(CompiledMaterialProgram::Wgsl(program)))
}
