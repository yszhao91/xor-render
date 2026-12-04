//! 显式Module资产检查合同；报告只保有界反射，不拥有IR或GPU Ready状态。
mod capacity;
mod cooked;
mod library;
mod library_set;
pub use library::{ModuleLibraryBinding, ModuleLibraryRecipe, ModuleLibraryReport};
pub(crate) use library_set::LibraryPublication;
pub use library_set::{
    ModuleLibrariesReport, ModuleLibraryLinkRecipe, ModuleLibrarySourceRecipe,
    ModuleLibrarySourceReport,
};
#[cfg(test)]
mod cooked_tests;
mod publication;
mod report;
pub(crate) mod source;
pub(crate) mod validation;
pub use cooked::CookedShaderModule;
pub use publication::PUBLISHED_SHADER_MODULE_MAX_BYTES;
pub use xor_xsl::shader_module::{ShaderModuleLimits, ShaderModuleOptions, ShaderModuleTarget};
pub(crate) mod wire;

pub(crate) use report::CheckedModule;
pub use report::{ModuleCompileReport, ModuleCompileRequest, ShaderModuleLanguage};

#[cfg(test)]
mod publication_tests;
#[cfg(test)]
mod tests;
