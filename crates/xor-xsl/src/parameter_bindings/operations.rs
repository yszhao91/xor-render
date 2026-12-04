//! 每层操作只表达显式覆盖或恢复程序默认；缺项由父链Owner解释为继承。
use super::MaterialParameterBindingError as Error;
use crate::parameter_interface::{MaterialParameterValue, validate_material_parameter_name};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum MaterialParameterOverride {
    Set {
        #[serde(
            deserialize_with = "crate::parameter_interface::deserialize_material_parameter_name"
        )]
        name: Box<str>,
        value: MaterialParameterValue,
    },
    Reset {
        #[serde(
            deserialize_with = "crate::parameter_interface::deserialize_material_parameter_name"
        )]
        name: Box<str>,
    },
}

impl MaterialParameterOverride {
    /// 原UTF-8外名，不是Shader密集槽或Python局部变量名。
    pub fn name(&self) -> &str {
        match self {
            Self::Set { name, .. } | Self::Reset { name } => name,
        }
    }
    pub(super) fn validate(&self) -> Result<(), Error> {
        validate_material_parameter_name(self.name())?;
        if let Self::Set { value, .. } = self {
            value.validate()?;
        }
        Ok(())
    }
}
