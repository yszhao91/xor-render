//! 材质域是同一XMT的显式用途，不通过编译失败猜测另一种语言或后端。
use super::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialDomain {
    #[default]
    Surface,
    PostProcess,
}

impl MaterialPayload {
    pub(super) fn validate_domain(&self) -> XorResult<()> {
        match self.domain {
            MaterialDomain::Surface => {
                if matches!(self.program, Some(MaterialProgramSource::Module { .. })) {
                    return Err(XorError::message("Surface材质不能使用Module用途入口"));
                }
            }
            MaterialDomain::PostProcess => {
                if self.parent.is_some()
                    || self.graph.is_some()
                    || self.parameters != MaterialParameterPayload::default()
                    || self.textures != MaterialTexturePayload::default()
                {
                    return Err(XorError::message(
                        "当前PostProcess不接受父实例、Graph、PBR/named参数或材质纹理槽",
                    ));
                }
                if !matches!(self.program, Some(MaterialProgramSource::Module { .. })) {
                    return Err(XorError::message(
                        "PostProcess必须显式引用Module及VS/FS入口",
                    ));
                }
            }
        }
        Ok(())
    }
}
