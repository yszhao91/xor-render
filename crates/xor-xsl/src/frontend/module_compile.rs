//! 通用Module前端最终只进入同一Naga核；不改写资源/entry、不追加Surface ABI。
use super::{PythonFrontend, ShaderModuleFrontend, source_map};
use crate::{
    XslDiagnostic,
    shader_module::{CompiledShaderModule, ShaderModuleOptions, compile_shader_module},
};
use std::sync::Arc;

/// 编译真正的Python Module声明；不把WGSL字符串或Surface函数当作Compute前端。
pub fn compile_python_module(
    source: &str,
    filename: &str,
    options: &ShaderModuleOptions,
) -> Result<Arc<CompiledShaderModule>, XslDiagnostic> {
    compile_module_with_frontend(&PythonFrontend, source, filename, options)
}
/// Rust/TS可实现同一无GPU/无材质接口的语言适配；未知语言不能按Python重解释。
pub fn compile_module_with_frontend(
    frontend: &dyn ShaderModuleFrontend,
    source: &str,
    filename: &str,
    options: &ShaderModuleOptions,
) -> Result<Arc<CompiledShaderModule>, XslDiagnostic> {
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
            "通用Module前端语言与作者声明不同",
        ));
    }
    let lowered = frontend.lower_module(source, filename)?;
    source_map::validate(&lowered.wgsl, &lowered.origins, source, filename)?;
    compile_shader_module(&lowered.wgsl, filename, options).map_err(|d| {
        source_map::remap_offset(
            &lowered.wgsl,
            &lowered.origins,
            source,
            filename,
            d.offset,
            format!("Module {:?}: {}", d.kind, d.message),
        )
    })
}
