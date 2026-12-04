use super::{LibraryPublication, ModuleLibrariesReport, ModuleLibraryReport};
use crate::{AssetId, AssetVersion, ImportResult, ImportedSourceProof};
use xor_xsl::shader_module::{ShaderModuleLimits, ShaderModuleReflection, ShaderModuleTarget};

/// 显式用途请求；入口选择、override和dispatch不属于Module Cook身份。
#[derive(Debug, Clone, Copy)]
pub struct ModuleCompileRequest {
    pub asset_id: AssetId,
    pub target: ShaderModuleTarget,
    pub limits: ShaderModuleLimits,
}

/// .xsl默认Python；.wgsl保完整原生Module，不按失败结果切换语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderModuleLanguage {
    Python,
    Wgsl,
}
impl ShaderModuleLanguage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::Wgsl => "wgsl",
        }
    }
    pub(crate) fn from_path(path: &std::path::Path) -> xor_base::XorResult<Self> {
        match path.extension().and_then(|s| s.to_str()) {
            Some(s) if s.eq_ignore_ascii_case("xsl") => Ok(Self::Python),
            Some(s) if s.eq_ignore_ascii_case("wgsl") => Ok(Self::Wgsl),
            _ => Err(xor_base::XorError::message(
                "Module检查仅接受.xsl或.wgsl作者源",
            )),
        }
    }
}

pub(crate) struct CheckedModule {
    pub digest: [u8; 32],
    pub reflection: ShaderModuleReflection,
    pub library: Option<LibraryPublication>,
}

/// 本次成功Cook的检查结果；反射不等于设备资格，不持编译IR或执行资源。
#[derive(Debug)]
pub struct ModuleCompileReport {
    asset_id: AssetId,
    version: AssetVersion,
    proof: ImportedSourceProof,
    target: ShaderModuleTarget,
    digest: [u8; 32],
    reflection: ShaderModuleReflection,
    library: Option<LibraryPublication>,
    language: ShaderModuleLanguage,
}
impl ModuleCompileReport {
    pub(crate) fn from_checked(
        imported: ImportResult,
        target: ShaderModuleTarget,
        language: ShaderModuleLanguage,
        checked: CheckedModule,
    ) -> Self {
        Self::from_parts(
            imported.asset_id,
            imported.version,
            imported
                .source_proof
                .expect("Module Importer声明并验证同次证明"),
            target,
            language,
            checked,
        )
    }
    pub(crate) fn from_parts(
        asset_id: AssetId,
        version: AssetVersion,
        proof: ImportedSourceProof,
        target: ShaderModuleTarget,
        language: ShaderModuleLanguage,
        checked: CheckedModule,
    ) -> Self {
        Self {
            asset_id,
            version,
            proof,
            target,
            language,
            digest: checked.digest,
            reflection: checked.reflection,
            library: checked.library,
        }
    }
    pub fn asset_id(&self) -> AssetId {
        self.asset_id
    }
    pub fn version(&self) -> AssetVersion {
        self.version
    }
    pub fn source_proof(&self) -> &ImportedSourceProof {
        &self.proof
    }
    pub fn target(&self) -> ShaderModuleTarget {
        self.target
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn reflection(&self) -> &ShaderModuleReflection {
        &self.reflection
    }
    /// 该入口随包发布的实际库依赖，普通Module无此字段。
    pub fn linked_library(&self) -> Option<&ModuleLibraryReport> {
        match self.library.as_ref()? {
            LibraryPublication::Single(value) => Some(value),
            LibraryPublication::Multiple(_) => None,
        }
    }
    /// 发布封套的实际多库依赖。
    pub fn linked_libraries(&self) -> Option<&ModuleLibrariesReport> {
        match self.library.as_ref()? {
            LibraryPublication::Single(_) => None,
            LibraryPublication::Multiple(value) => Some(value),
        }
    }
    /// 入口使用项目声明的库依赖，同一接口覆盖单库和多库。
    pub fn has_linked_libraries(&self) -> bool {
        self.library.is_some()
    }
    pub(super) fn library_report(&self) -> Option<&LibraryPublication> {
        self.library.as_ref()
    }
    pub fn language(&self) -> ShaderModuleLanguage {
        self.language
    }
}
