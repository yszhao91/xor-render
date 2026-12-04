//! 唯一Cook程序字段按用途保存；Surface继续共享原Core产物，不复制其IR。
use super::*;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "purpose", rename_all = "snake_case", deny_unknown_fields)]
pub enum MaterialCookArtifact {
    Surface {
        artifact: xor_xsl::MaterialProgramArtifact,
    },
    PostProcess {
        artifact: crate::PostProcessMaterialArtifact,
    },
}
impl MaterialCookArtifact {
    pub fn surface(&self) -> Option<&xor_xsl::MaterialProgramArtifact> {
        match self {
            Self::Surface { artifact } => Some(artifact),
            Self::PostProcess { .. } => None,
        }
    }
}
impl From<xor_xsl::MaterialProgramArtifact> for MaterialCookArtifact {
    fn from(artifact: xor_xsl::MaterialProgramArtifact) -> Self {
        Self::Surface { artifact }
    }
}

/// Worker同一目录中的不可变成功产物；实际Ready/Failed仍归原导入状态Owner。
#[derive(Debug, Clone, PartialEq)]
pub enum ReadyMaterialProgram {
    Surface(Arc<xor_xsl::CompiledMaterialProgram>),
    PostProcess(Arc<crate::PostProcessMaterialProgram>),
}
impl ReadyMaterialProgram {
    pub fn from_surface(program: Arc<xor_xsl::CompiledMaterialProgram>) -> Arc<Self> {
        Arc::new(Self::Surface(program))
    }
    /// Surface热路径只借原Core Arc；域不符不会回退内建材质。
    pub fn surface(&self) -> Option<&Arc<xor_xsl::CompiledMaterialProgram>> {
        match self {
            Self::Surface(p) => Some(p),
            Self::PostProcess(_) => None,
        }
    }
    pub fn post_process(&self) -> Option<&Arc<crate::PostProcessMaterialProgram>> {
        match self {
            Self::PostProcess(p) => Some(p),
            Self::Surface(_) => None,
        }
    }
    /// 首Post ABI只有当前Color/Depth/固定View，没有可读Host时间；Surface沿原可达反射。
    pub fn uses_time_seconds(&self) -> bool {
        self.surface().is_some_and(|p| p.uses_time_seconds())
    }
    /// 外层用途包装与原不可变产物的逻辑容量；共享目录由原唯一Arc去重规则计费。
    pub fn logical_bytes(&self) -> u64 {
        let wrapper = (std::mem::size_of::<Self>() + 2 * std::mem::size_of::<usize>()) as u64;
        wrapper
            + match self {
                Self::Surface(p) => {
                    p.logical_bytes()
                        + (std::mem::size_of::<xor_xsl::CompiledMaterialProgram>()
                            + 2 * std::mem::size_of::<usize>()) as u64
                }
                Self::PostProcess(p) => p.logical_bytes(),
            }
    }
    pub fn digest(&self) -> [u8; 32] {
        match self {
            Self::Surface(p) => p.digest(),
            Self::PostProcess(p) => p.digest(),
        }
    }
    pub fn matches_artifact(&self, artifact: &MaterialCookArtifact) -> bool {
        match (self, artifact) {
            (Self::Surface(p), MaterialCookArtifact::Surface { artifact }) => {
                p.matches_artifact(artifact)
            }
            (Self::PostProcess(p), MaterialCookArtifact::PostProcess { artifact }) => {
                p.artifact() == artifact
            }
            _ => false,
        }
    }
}

impl MaterialPayload {
    /// 使用同次真实Cook身份和Proof；仅Surface便利调用允许没有导入身份。
    pub fn compile_ready_program(
        &self,
        filename: &str,
        identity: Option<(
            crate::AssetId,
            crate::AssetVersion,
            &crate::ImportedSourceProof,
        )>,
    ) -> XorResult<Option<Arc<ReadyMaterialProgram>>> {
        self.validate_cooked_program()?;
        self.program_artifact()
            .map(|a| match a {
                MaterialCookArtifact::Surface { artifact } => {
                    xor_xsl::compile_material_program(&artifact, filename)
                        .map(|p| Arc::new(ReadyMaterialProgram::Surface(p)))
                }
                MaterialCookArtifact::PostProcess { artifact } => {
                    let (id, version, proof) = identity.ok_or_else(|| {
                        XorError::message(
                            "PostProcess必须使用同次真实Material Cook身份/Proof，不能猜AssetId",
                        )
                    })?;
                    crate::PostProcessMaterialProgram::from_cook(
                        id,
                        version,
                        proof.clone(),
                        artifact,
                    )
                    .map(|p| Arc::new(ReadyMaterialProgram::PostProcess(Arc::new(p))))
                }
            })
            .transpose()
    }
}
