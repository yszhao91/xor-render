//! wire暂存只容纳单个标量或最多4个数值分量，不建立通用动态JSON树。
use serde::{Deserialize, Deserializer, de};
use std::fmt;

#[derive(Clone, Copy)]
pub(super) enum Number {
    Signed(i64),
    Unsigned(u64),
    Float(f64),
}
impl Number {
    pub(super) fn float(self) -> f32 {
        match self {
            Self::Signed(value) => value as f32,
            Self::Unsigned(value) => value as f32,
            Self::Float(value) => value as f32,
        }
    }
    pub(super) fn i32(self) -> Option<i32> {
        match self {
            Self::Signed(value) => value.try_into().ok(),
            Self::Unsigned(value) => value.try_into().ok(),
            Self::Float(_) => None,
        }
    }
    pub(super) fn u32(self) -> Option<u32> {
        match self {
            Self::Signed(value) => value.try_into().ok(),
            Self::Unsigned(value) => value.try_into().ok(),
            Self::Float(_) => None,
        }
    }
}

struct NumberVisitor;
impl de::Visitor<'_> for NumberVisitor {
    type Value = Number;
    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("材质数值分量")
    }
    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Number, E> {
        Ok(Number::Signed(value))
    }
    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Number, E> {
        Ok(Number::Unsigned(value))
    }
    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Number, E> {
        Ok(Number::Float(value))
    }
}
impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NumberVisitor)
    }
}

pub(super) enum Literal {
    Bool(bool),
    Number(Number),
    Vector([Number; 4], usize),
}
struct LiteralVisitor;
impl<'de> de::Visitor<'de> for LiteralVisitor {
    type Value = Literal;
    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("材质标量或最多4个数值分量")
    }
    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Literal, E> {
        Ok(Literal::Bool(value))
    }
    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Literal, E> {
        Ok(Literal::Number(Number::Signed(value)))
    }
    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Literal, E> {
        Ok(Literal::Number(Number::Unsigned(value)))
    }
    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Literal, E> {
        Ok(Literal::Number(Number::Float(value)))
    }
    fn visit_seq<A: de::SeqAccess<'de>>(self, mut sequence: A) -> Result<Literal, A::Error> {
        let mut values = [Number::Signed(0); 4];
        let mut count = 0;
        while count < values.len() {
            let Some(value) = sequence.next_element::<Number>()? else {
                return Ok(Literal::Vector(values, count));
            };
            values[count] = value;
            count += 1;
        }
        struct RejectExtra;
        impl<'de> de::DeserializeSeed<'de> for RejectExtra {
            type Value = ();
            fn deserialize<D: Deserializer<'de>>(self, _: D) -> Result<(), D::Error> {
                Err(de::Error::custom("材质向量最多4个分量"))
            }
        }
        // SeqAccess先判断是否结束；若有第5项，seed在解析它的内容前直接拒绝。
        let _ = sequence.next_element_seed(RejectExtra)?;
        Ok(Literal::Vector(values, count))
    }
}
impl<'de> Deserialize<'de> for Literal {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(LiteralVisitor)
    }
}
