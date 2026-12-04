//! 不可信Cook目录只保原Module wire；所有执行准备仍由共同Core复验。
use crate::shader_module_asset::{self as module, wire};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use xor_base::{XorError, XorResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostProcessMaterialArtifact {
    pub(crate) source_path: String,
    pub(crate) vertex_entry: String,
    pub(crate) fragment_entry: String,
    pub(crate) module: Arc<[u8]>,
}
impl PostProcessMaterialArtifact {
    pub(crate) fn capture(
        source: &str,
        path: &str,
        vertex_entry: &str,
        fragment_entry: &str,
        target_naga_bits: u64,
    ) -> XorResult<Self> {
        let language = module::ShaderModuleLanguage::from_path(std::path::Path::new(path))?;
        let target =
            module::ShaderModuleTarget::from_naga29_bits(target_naga_bits).map_err(wire::fail)?;
        let options = module::ShaderModuleOptions {
            target,
            ..Default::default()
        };
        let (bytes, checked) = module::source::compile_captured(source, path, language, options)?;
        super::contract::validate(&checked.reflection, vertex_entry, fragment_entry)?;
        Ok(Self {
            source_path: path.into(),
            vertex_entry: vertex_entry.into(),
            fragment_entry: fragment_entry.into(),
            module: bytes.into(),
        })
    }
    pub(crate) fn validate(&self) -> XorResult<module::CheckedModule> {
        crate::ImportedSourceDependency::validate_project_path(&self.source_path)?;
        let artifact = wire::decode(&self.module)?;
        let language =
            module::ShaderModuleLanguage::from_path(std::path::Path::new(&self.source_path))?;
        let checked = module::validation::validate(
            &self.module,
            language,
            artifact.target,
            Default::default(),
            &self.source_path,
        )?;
        super::contract::validate(
            &checked.reflection,
            &self.vertex_entry,
            &self.fragment_entry,
        )?;
        Ok(checked)
    }
    pub(crate) fn matches_source(&self, source: &crate::MaterialProgramSource) -> bool {
        match source {
            crate::MaterialProgramSource::Module {
                path,
                vertex_entry,
                fragment_entry,
                target_naga_bits,
            } => {
                self.source_path == *path
                    && self.vertex_entry == *vertex_entry
                    && self.fragment_entry == *fragment_entry
                    && wire::decode(&self.module)
                        .is_ok_and(|a| a.target.naga29_bits() == *target_naga_bits)
            }
            _ => false,
        }
    }
    pub(crate) fn validate_entries(vertex: &str, fragment: &str) -> XorResult<()> {
        if vertex.is_empty()
            || fragment.is_empty()
            || vertex.len() > 256
            || fragment.len() > 256
            || vertex == fragment
            || vertex.chars().chain(fragment.chars()).any(char::is_control)
        {
            return Err(XorError::message(
                "PostProcess要求不同且有界的实际VS/FS作者入口",
            ));
        }
        Ok(())
    }
}
