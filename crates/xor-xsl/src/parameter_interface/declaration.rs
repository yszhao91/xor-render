//! 一个声明只拥有稳定名称与有类型默认值，不重复保存type或实例override。
use super::{
    MaterialParameterInterfaceError as Error, MaterialParameterType, MaterialParameterValue, name,
};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// 已验证声明；所有字段只读，外部不能在准入后改写身份或默认值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialParameterDeclaration {
    #[serde(deserialize_with = "name::deserialize")]
    name: Box<str>,
    default: MaterialParameterValue,
}

impl MaterialParameterDeclaration {
    /// 进入不可变目录前检查原UTF-8名称和默认值；不执行作者代码。
    pub fn new(name: String, default: MaterialParameterValue) -> Result<Self, Error> {
        name::validate_material_parameter_name(&name)?;
        default.validate()?;
        Ok(Self {
            name: name.into_boxed_str(),
            default,
        })
    }
    /// 原UTF-8名称是持久身份，不是当前布局的dense ordinal。
    pub fn name(&self) -> &str {
        &self.name
    }
    /// 默认值由程序声明拥有；XMT实例override不会改写它。
    pub fn default_value(&self) -> &MaterialParameterValue {
        &self.default
    }
    /// 类型始终来自默认值tag。
    pub fn value_type(&self) -> MaterialParameterType {
        self.default.value_type()
    }
    /// 验证后声明输出固定cell，不需要另存一份可漂移的编码缓存。
    pub fn default_cell(&self) -> [u32; 4] {
        self.default.canonical_words()
    }
    /// 可逆UTF-8 hex符号，固定终止词抵抗Writer尾数字命名规则；与dense slot无关。
    pub fn native_symbol(&self) -> String {
        let mut symbol = String::with_capacity(20 + self.name.len() * 2);
        symbol.push_str("xsl_parameter_");
        for byte in self.name.as_bytes() {
            write!(symbol, "{byte:02x}").expect("写入String不会失败");
        }
        symbol.push_str("_value");
        symbol
    }
}
