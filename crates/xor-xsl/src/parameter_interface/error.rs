//! 精确接口错误供不同作者前端映射原源位置；这里不猜测文件或项目路径。
use std::fmt;

/// 声明、有限数值与cell编码的共同准入错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaterialParameterInterfaceError {
    TooManyDeclarations { count: usize },
    EmptyName,
    NameTooLong { bytes: usize },
    ControlCharacterInName,
    DuplicateName(String),
    NonFinite { component: usize },
    InvalidBoolWord(u32),
    NonZeroPadding { word: usize },
}

impl fmt::Display for MaterialParameterInterfaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyDeclarations { count } => {
                write!(formatter, "材质参数最多32项，实际至少{count}项")
            }
            Self::EmptyName => formatter.write_str("材质参数名称不能为空"),
            Self::NameTooLong { bytes } => {
                write!(formatter, "材质参数名称最多64个UTF-8字节，实际{bytes}字节")
            }
            Self::ControlCharacterInName => formatter.write_str("材质参数名称不能包含控制字符"),
            Self::DuplicateName(name) => write!(formatter, "材质参数名称重复：{name}"),
            Self::NonFinite { component } => {
                write!(formatter, "材质参数第{component}分量必须为有限f32")
            }
            Self::InvalidBoolWord(word) => write!(formatter, "材质bool参数仅接受0或1，实际{word}"),
            Self::NonZeroPadding { word } => {
                write!(formatter, "材质参数cell第{word}个尾字必须为零")
            }
        }
    }
}
impl std::error::Error for MaterialParameterInterfaceError {}
