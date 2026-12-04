//! 名称验证只观察原UTF-8与控制字符，不隐式改写作者身份。
use super::{MAX_MATERIAL_PARAMETER_NAME_BYTES, MaterialParameterInterfaceError as Error};
use serde::{Deserializer, de};
use std::fmt;

pub fn validate_material_parameter_name(name: &str) -> Result<(), Error> {
    if name.is_empty() {
        return Err(Error::EmptyName);
    }
    if name.len() > MAX_MATERIAL_PARAMETER_NAME_BYTES {
        return Err(Error::NameTooLong { bytes: name.len() });
    }
    if name.chars().any(char::is_control) {
        return Err(Error::ControlCharacterInName);
    }
    Ok(())
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Box<str>, D::Error> {
    struct NameVisitor;
    impl de::Visitor<'_> for NameVisitor {
        type Value = Box<str>;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("1至64字节且无控制字符的UTF-8参数名称")
        }
        fn visit_str<E: de::Error>(self, value: &str) -> Result<Box<str>, E> {
            validate_material_parameter_name(value).map_err(E::custom)?;
            Ok(value.into())
        }
        fn visit_string<E: de::Error>(self, value: String) -> Result<Box<str>, E> {
            validate_material_parameter_name(&value).map_err(E::custom)?;
            Ok(value.into_boxed_str())
        }
    }
    deserializer.deserialize_string(NameVisitor)
}
