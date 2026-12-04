//! 显式无阶段函数库。不持设备资源，只有绑定到真实消费者后才获得入口阶段。
mod admission;
mod consume;
#[cfg(test)]
mod gpu;
mod scope;
use super::*;
use std::{collections::BTreeMap, sync::Arc};

/// 导出首版支持可按值传递的 concrete 标量和向量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderLibraryValueType {
    pub scalar: ShaderScalarType,
    pub lanes: u8,
}

/// 来自验证后真实函数的签名及原作者 Unicode 位置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderLibraryExport {
    pub name: String,
    pub arguments: Vec<ShaderLibraryValueType>,
    pub result: ShaderLibraryValueType,
    pub line: usize,
    pub column: usize,
}

/// 使用有效的本地函数作为显式导入桩。其签名须与真实导出一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderLibraryImport<'a> {
    pub placeholder: &'a str,
    pub export: &'a str,
}

/// 一个库及其显式绑定。多库调用方先按真实稳定资产顺序装配此目录。
#[derive(Clone, Copy)]
pub struct ShaderLibraryBindings<'a> {
    pub library: &'a CompiledShaderLibrary,
    pub imports: &'a [ShaderLibraryImport<'a>],
}

/// 项目库链接只接已具备产品 Host 的基线阶段。Compute 是原缺省合同。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShaderLibraryEntryStage {
    #[default]
    Compute,
    Vertex,
    Fragment,
}
impl ShaderLibraryEntryStage {
    /// 省略缺省值，保留原 Compute 来源和发布形状。
    pub fn is_compute(&self) -> bool {
        *self == Self::Compute
    }

    /// 核对 Library 声明的入口及阶段目录，编译与离源包校验共用。
    pub fn matches_entries<'a>(
        self,
        entry: &str,
        entries: impl IntoIterator<Item = (&'a str, ShaderModuleStage)>,
    ) -> bool {
        use ShaderModuleStage::{Compute, Fragment, Vertex};
        let (bound, companion) = match self {
            Self::Compute => (Compute, None),
            Self::Vertex => (Vertex, Some(Fragment)),
            Self::Fragment => (Fragment, Some(Vertex)),
        };
        let (mut found_bound, mut found_companion) = (false, false);
        for (name, stage) in entries {
            if stage == bound && name == entry && !found_bound {
                found_bound = true;
            } else if companion == Some(stage) && !found_companion {
                found_companion = true;
            } else {
                return false;
            }
        }
        found_bound && found_companion == companion.is_some()
    }
}

/// 编译时私有IR和公开显式导出目录。不能交给 Compute 入口或直接发布执行。
#[derive(Debug)]
pub struct CompiledShaderLibrary {
    module: CompiledShaderModule,
    filename: String,
    digest: [u8; 32],
    exports: Vec<ShaderLibraryExport>,
    handles: BTreeMap<String, naga::Handle<naga::Function>>,
}

impl CompiledShaderLibrary {
    /// 无 stage 或生成消费代码的作者原文。
    pub fn source(&self) -> &str {
        self.module.source()
    }
    /// 编译诊断所用作者文件标识。
    pub fn filename(&self) -> &str {
        &self.filename
    }
    /// 稳定按显式导出名排序的真实函数签名。
    pub fn exports(&self) -> &[ShaderLibraryExport] {
        &self.exports
    }
    /// 当前库已验证 IR 的条目数，供同时持有多个库的调用者收费。
    pub fn ir_items(&self) -> usize {
        self.module.reflection().ir_items
    }
    /// 原作者源码、公共编译器与显式导出目录的身份。
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
}

/// 以同一 WGSL 核编译无阶段程序，并按作者显式目录核对真实函数签名。
pub fn compile_shader_library(
    source: &str,
    filename: &str,
    exports: &[&str],
    options: &ShaderModuleOptions,
) -> Result<CompiledShaderLibrary, ShaderModuleDiagnostic> {
    if options.target != ShaderModuleTarget::default() {
        return Err(ShaderModuleDiagnostic::at(
            source,
            filename,
            0,
            ShaderModuleDiagnosticKind::Target,
            "首版纯函数Library使用基线WGSL目标",
        ));
    }
    let module = compile::compile_checked(source, filename, options, false)?;
    let (signatures, handles) = admission::exports(&module, filename, exports)?;
    let digest = identity::library_digest(source, handles.keys());
    Ok(CompiledShaderLibrary {
        module,
        filename: filename.into(),
        digest,
        exports: signatures,
        handles,
    })
}

/// 解析、绑定并验证一个真实阶段消费者，返回可走原特化/Host的独立派生WGSL Module。
pub fn link_shader_library(
    source: &str,
    filename: &str,
    library: &CompiledShaderLibrary,
    imports: &[ShaderLibraryImport<'_>],
    options: &ShaderModuleOptions,
) -> Result<Arc<CompiledShaderModule>, ShaderModuleDiagnostic> {
    consume::link(
        source,
        filename,
        &[ShaderLibraryBindings { library, imports }],
        options,
        None,
    )
}

/// 项目附带明确的 Compute 入口及其实际可达绑定，供同一 Cook 生成阶段程序。
pub fn link_shader_library_compute_entry(
    source: &str,
    filename: &str,
    entry: &str,
    library: &CompiledShaderLibrary,
    imports: &[ShaderLibraryImport<'_>],
    options: &ShaderModuleOptions,
) -> Result<Arc<CompiledShaderModule>, ShaderModuleDiagnostic> {
    link_shader_libraries_compute_entry(
        source,
        filename,
        entry,
        &[ShaderLibraryBindings { library, imports }],
        options,
    )
}

/// 将多个纯库在一次重映射中绑定到真实 Compute 入口。库与导入名称不作模糊匹配。
pub fn link_shader_libraries_compute_entry(
    source: &str,
    filename: &str,
    entry: &str,
    libraries: &[ShaderLibraryBindings<'_>],
    options: &ShaderModuleOptions,
) -> Result<Arc<CompiledShaderModule>, ShaderModuleDiagnostic> {
    link_shader_libraries_entry(
        source,
        filename,
        entry,
        ShaderLibraryEntryStage::Compute,
        libraries,
        options,
    )
}

/// 绑定一个指定阶段的调用闭包。图形阶段使用同一作者 Module 中既有 VS/FS。
pub fn link_shader_libraries_entry(
    source: &str,
    filename: &str,
    entry: &str,
    stage: ShaderLibraryEntryStage,
    libraries: &[ShaderLibraryBindings<'_>],
    options: &ShaderModuleOptions,
) -> Result<Arc<CompiledShaderModule>, ShaderModuleDiagnostic> {
    consume::link(source, filename, libraries, options, Some((entry, stage)))
}
