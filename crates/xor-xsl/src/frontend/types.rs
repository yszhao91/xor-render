//! 前端适配合同不暴露Naga类型；Rust/TS可实现同一接口，不另建材质或GPU事务。
use crate::{XslDiagnostic, XslLanguage};

/// 已生成WGSL字节范围到原AST起点的映射；不是编辑器布局或GPU资源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedOrigin {
    pub generated_start: usize,
    pub generated_end: usize,
    pub source_start: usize,
    /// 标准函数仍定位到原standard.xsl，不能误标为用户文件。
    pub standard: bool,
}

/// 尚未验证的前端输出；只能交共同编译器，不能作为可信IR或GPU程序使用。
#[derive(Debug, Clone)]
pub struct LoweredShader {
    pub wgsl: String,
    pub origins: Vec<GeneratedOrigin>,
    /// 与Native/Artifact共用的已验证声明目录；不包含XMT实例override。
    pub interface: std::sync::Arc<crate::MaterialParameterInterface>,
}

/// 通用Module草稿只含代码与来源，不把材质参数目录变成所有shader的上限。
#[derive(Debug, Clone)]
pub struct LoweredModule {
    pub wgsl: String,
    pub origins: Vec<GeneratedOrigin>,
}

/// 通用Module语言适配；与Surface前端共享实现，不附加材质上下文。
pub trait ShaderModuleFrontend {
    fn language(&self) -> XslLanguage;
    fn lower_module(&self, source: &str, filename: &str) -> Result<LoweredModule, XslDiagnostic>;
}

/// Python/Rust/TypeScript共享的冷编译边界，不执行宿主代码，不拥有XMT参数或GPU。
/// 实现须保语义、控制流和来源；所有输出再次经过同一个Shader合同与Naga验证。
pub trait ShaderFrontend {
    fn language(&self) -> XslLanguage;
    fn lower(&self, source: &str, filename: &str) -> Result<LoweredShader, XslDiagnostic>;
}

/// 内置Python前端；无状态，真实数值路径仍在Rust编译器和GPU中执行。
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonFrontend;
impl ShaderFrontend for PythonFrontend {
    fn language(&self) -> XslLanguage {
        XslLanguage::Python
    }
    fn lower(&self, source: &str, filename: &str) -> Result<LoweredShader, XslDiagnostic> {
        crate::python::lower_module(source, filename)
    }
}

impl ShaderModuleFrontend for PythonFrontend {
    fn language(&self) -> XslLanguage {
        XslLanguage::Python
    }
    fn lower_module(&self, source: &str, filename: &str) -> Result<LoweredModule, XslDiagnostic> {
        crate::python::lower_shader_module(source, filename)
    }
}
