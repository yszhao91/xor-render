//! 多语言前端只提交可追溯的模块草稿；验证、IR和执行后端统一拥有。
mod compile;
mod module_compile;
mod source_map;
mod types;

pub use compile::{compile_with_frontend, compile_xsl};
pub use module_compile::{compile_module_with_frontend, compile_python_module};
pub use types::{
    GeneratedOrigin, LoweredModule, LoweredShader, PythonFrontend, ShaderFrontend,
    ShaderModuleFrontend,
};
#[cfg(test)]
mod tests;
