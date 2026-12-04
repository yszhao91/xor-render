//! 顺序无关但有界的tag/value读取，不缓存任意数组或通用JSON值树。
use super::{MaterialParameterType as Type, MaterialParameterValue as Value, literal::Literal};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer, de,
    ser::{self, SerializeStruct},
};
use std::fmt;

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.validate().map_err(ser::Error::custom)?;
        let mut object = serializer.serialize_struct("MaterialParameterValue", 2)?;
        object.serialize_field("type", self.value_type().wire_tag())?;
        match self {
            Self::Bool(value) => object.serialize_field("value", value)?,
            Self::I32(value) => object.serialize_field("value", value)?,
            Self::U32(value) => object.serialize_field("value", value)?,
            Self::F32(value) => object.serialize_field("value", value)?,
            Self::Vec2(value) => object.serialize_field("value", value)?,
            Self::Vec3(value) => object.serialize_field("value", value)?,
            Self::Vec4(value) => object.serialize_field("value", value)?,
        }
        object.end()
    }
}

enum Field {
    Type,
    Value,
}
impl<'de> Deserialize<'de> for Field {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = Field;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("type或value字段")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Field, E> {
                match value {
                    "type" => Ok(Field::Type),
                    "value" => Ok(Field::Value),
                    _ => Err(E::custom("材质参数值只允许type/value字段")),
                }
            }
        }
        deserializer.deserialize_identifier(Visitor)
    }
}

struct ValueTag(Type);
impl<'de> Deserialize<'de> for ValueTag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = ValueTag;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("bool/i32/u32/f32/vec2/vec3/vec4类型tag")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<ValueTag, E> {
                Ok(ValueTag(match value {
                    "bool" => Type::Bool,
                    "i32" => Type::I32,
                    "u32" => Type::U32,
                    "f32" => Type::F32,
                    "vec2" => Type::Vec2,
                    "vec3" => Type::Vec3,
                    "vec4" => Type::Vec4,
                    _ => return Err(E::custom("未知材质参数类型tag")),
                }))
            }
        }
        deserializer.deserialize_str(Visitor)
    }
}

fn typed<E: de::Error>(value_type: Type, literal: Literal) -> Result<Value, E> {
    let wrong = || E::custom("材质参数tag与值的类型/分量数不匹配");
    let value = match (value_type, literal) {
        (Type::Bool, Literal::Bool(value)) => Value::Bool(value),
        (Type::I32, Literal::Number(value)) => Value::I32(value.i32().ok_or_else(wrong)?),
        (Type::U32, Literal::Number(value)) => Value::U32(value.u32().ok_or_else(wrong)?),
        (Type::F32, Literal::Number(value)) => Value::F32(value.float()),
        (Type::Vec2, Literal::Vector(value, 2)) => {
            Value::Vec2([value[0].float(), value[1].float()])
        }
        (Type::Vec3, Literal::Vector(value, 3)) => {
            Value::Vec3([value[0].float(), value[1].float(), value[2].float()])
        }
        (Type::Vec4, Literal::Vector(value, 4)) => Value::Vec4(value.map(|v| v.float())),
        _ => return Err(wrong()),
    };
    value.validate().map_err(E::custom)?;
    Ok(value)
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> de::Visitor<'de> for Visitor {
            type Value = Value;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("有界且严格typed的材质参数值")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut object: A) -> Result<Value, A::Error> {
                let mut tag = None;
                let mut value = None;
                while let Some(field) = object.next_key()? {
                    match field {
                        Field::Type => {
                            if tag.is_some() {
                                return Err(de::Error::duplicate_field("type"));
                            }
                            tag = Some(object.next_value::<ValueTag>()?.0);
                        }
                        Field::Value => {
                            if value.is_some() {
                                return Err(de::Error::duplicate_field("value"));
                            }
                            value = Some(object.next_value::<Literal>()?);
                        }
                    }
                }
                typed(
                    tag.ok_or_else(|| de::Error::missing_field("type"))?,
                    value.ok_or_else(|| de::Error::missing_field("value"))?,
                )
            }
        }
        deserializer.deserialize_struct("MaterialParameterValue", &["type", "value"], Visitor)
    }
}
