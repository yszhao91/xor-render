//! 绑定错误保原名称和类型，不静默改值或跳过遗留覆盖。
use crate::parameter_interface::{MaterialParameterInterfaceError, MaterialParameterType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaterialParameterBindingError {
    Interface(MaterialParameterInterfaceError),
    TooManyOverrides {
        count: usize,
    },
    DuplicateOverride {
        name: String,
    },
    UnknownParameter {
        name: String,
    },
    TypeMismatch {
        name: String,
        expected: MaterialParameterType,
        actual: MaterialParameterType,
    },
}

impl From<MaterialParameterInterfaceError> for MaterialParameterBindingError {
    fn from(error: MaterialParameterInterfaceError) -> Self {
        Self::Interface(error)
    }
}

impl std::fmt::Display for MaterialParameterBindingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Interface(error) => write!(f, "命名参数覆盖无效：{error}"),
            Self::TooManyOverrides { count } => write!(f, "参数覆盖{count}项超过32项"),
            Self::DuplicateOverride { name } => write!(f, "同层参数覆盖名称重复：{name}"),
            Self::UnknownParameter { name } => write!(f, "当前程序未声明命名参数：{name}"),
            Self::TypeMismatch {
                name,
                expected,
                actual,
            } => {
                write!(f, "命名参数{name}要求{expected:?}，实际为{actual:?}")
            }
        }
    }
}
impl std::error::Error for MaterialParameterBindingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Interface(error) => Some(error),
            _ => None,
        }
    }
}
