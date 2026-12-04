//! 原材质程序引用只选择代码及用途；参数/纹理/历史仍归同一XMT。
use super::*;
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MaterialProgramSource {
    Xsl {
        path: String,
    },
    Wgsl {
        path: String,
        #[serde(default)]
        interface: std::sync::Arc<xor_xsl::MaterialParameterInterface>,
    },
    /// Module语义不被Surface ABI裁剪；domain另行决定实际Host准入。
    Module {
        path: String,
        vertex_entry: String,
        fragment_entry: String,
        #[serde(default)]
        target_naga_bits: u64,
    },
}
impl MaterialProgramSource {
    pub fn path(&self) -> &str {
        match self {
            Self::Xsl { path } | Self::Wgsl { path, .. } | Self::Module { path, .. } => path,
        }
    }
    pub(super) fn validate_path(&self) -> XorResult<()> {
        let path = self.path();
        crate::ImportedSourceDependency::validate_project_path(path)?;
        let valid = match self {
            Self::Xsl { .. } => Path::new(path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("xsl")),
            Self::Wgsl { .. } => Path::new(path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("wgsl")),
            Self::Module {
                vertex_entry,
                fragment_entry,
                target_naga_bits,
                ..
            } => {
                crate::PostProcessMaterialArtifact::validate_entries(vertex_entry, fragment_entry)?;
                crate::shader_module_asset::ShaderModuleTarget::from_naga29_bits(*target_naga_bits)
                    .map_err(|e| XorError::message(e.to_string()))?;
                crate::shader_module_asset::ShaderModuleLanguage::from_path(Path::new(path))?;
                true
            }
        };
        if !valid {
            return Err(XorError::message("材质程序后缀与显式语言用途不一致"));
        }
        Ok(())
    }
}
impl MaterialPayload {
    pub(super) fn validate_author_program(&self) -> XorResult<()> {
        if self.artifact.is_some() {
            return Err(XorError::message(
                "artifact仅供Cook派生，不能作为XMT/TOML作者源",
            ));
        }
        Ok(())
    }
    /// 同一冷用途入口；Graph作者只共享原Arc归一，不增加第二份图。
    pub fn program_artifact(&self) -> Option<MaterialCookArtifact> {
        self.artifact.clone().or_else(|| match &self.graph {
            Some(crate::MaterialGraphOverride::Graph(graph)) => Some(
                xor_xsl::MaterialProgramArtifact::Graph {
                    graph: graph.clone(),
                }
                .into(),
            ),
            _ => None,
        })
    }
    pub fn validate_cooked_program(&self) -> XorResult<()> {
        self.validate()?;
        if matches!(self.graph, Some(crate::MaterialGraphOverride::Graph(_))) {
            return Err(XorError::message("Cook不能保留Graph作者字段，请重新Cook"));
        }
        if self.program.is_some() && self.artifact.is_none() {
            return Err(XorError::message("Cook代码引用缺统一程序artifact"));
        }
        Ok(())
    }
    pub(super) fn validate_program_artifact(&self) -> XorResult<()> {
        if self.program.is_some() && self.graph.is_some() {
            return Err(XorError::message("XMT内联图与程序引用不能同时创作"));
        }
        if self.artifact.is_some() && (self.schema != MATERIAL_SCHEMA_V12 || self.graph.is_some()) {
            return Err(XorError::message(
                "统一artifact仅用于xor-material/12且不能与graph并存",
            ));
        }
        match &self.artifact {
            None => Ok(()),
            Some(MaterialCookArtifact::PostProcess { artifact }) => {
                if self.domain != MaterialDomain::PostProcess
                    || !self
                        .program
                        .as_ref()
                        .is_some_and(|p| artifact.matches_source(p))
                {
                    return Err(XorError::message(
                        "PostProcess Cook用途/Module来源与作者声明不同",
                    ));
                }
                artifact.validate().map(|_| ())
            }
            Some(MaterialCookArtifact::Surface { artifact }) => {
                self.validate_surface_artifact(artifact)
            }
        }
    }
    fn validate_surface_artifact(
        &self,
        artifact: &xor_xsl::MaterialProgramArtifact,
    ) -> XorResult<()> {
        if self.domain != MaterialDomain::Surface {
            return Err(XorError::message("Surface artifact不能用于PostProcess"));
        }
        if let (
            xor_xsl::MaterialProgramArtifact::Wgsl { interface, .. },
            Some(MaterialProgramSource::Wgsl {
                interface: declared,
                ..
            }),
        ) = (artifact, &self.program)
        {
            if interface != declared {
                return Err(XorError::message("Native Cook接口与同次XMT声明不一致"));
            }
        }
        if !matches!(
            (artifact, &self.program),
            (xor_xsl::MaterialProgramArtifact::Graph { .. }, None)
                | (
                    xor_xsl::MaterialProgramArtifact::Wgsl { .. },
                    Some(MaterialProgramSource::Wgsl { .. } | MaterialProgramSource::Xsl { .. })
                )
        ) {
            return Err(XorError::message("材质程序来源与Cook artifact类型不同"));
        }
        xor_xsl::compile_material_program(artifact, "<material-cook>").map(|_| ())
    }
    pub(super) fn author_dependencies(&self) -> XorResult<BTreeMap<&str, &str>> {
        let mut result = BTreeMap::new();
        for (uri, kind) in self
            .parent
            .iter()
            .map(|p| (p.as_str(), "xor.material"))
            .chain(self.textures.dependencies().map(|p| (p, "xor.texture")))
            .chain(self.program.iter().map(|p| (p.path(), "xor.shader")))
        {
            if result.insert(uri, kind).is_some_and(|old| old != kind) {
                return Err(XorError::message("XMT同一依赖URI不能承担不同资源类型"));
            }
        }
        Ok(result)
    }
}
