//! 结构化流式摘要；保浮点位和字段边界，不创建材质JSON或复制像素。
mod map;
use serde::ser::{self, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug)]
pub(super) enum HashError {
    Limit { required: u64, limit: u64 },
    Unsupported,
}
impl std::fmt::Display for HashError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HLOD流式摘要失败：{self:?}")
    }
}
impl std::error::Error for HashError {}
impl ser::Error for HashError {
    fn custom<T: std::fmt::Display>(_: T) -> Self {
        Self::Unsupported
    }
}

pub(super) struct CanonicalHash<'a> {
    hash: Sha256,
    used: &'a mut u64,
    limit: u64,
}
impl<'a> CanonicalHash<'a> {
    pub(super) fn new(used: &'a mut u64, limit: u64) -> Self {
        Self {
            hash: Sha256::new(),
            used,
            limit,
        }
    }
    pub(super) fn bytes(&mut self, value: &[u8]) -> Result<(), HashError> {
        let required = self
            .used
            .checked_add(value.len() as u64)
            .unwrap_or(u64::MAX);
        if required > self.limit {
            return Err(HashError::Limit {
                required,
                limit: self.limit,
            });
        }
        *self.used = required;
        self.hash.update(value);
        Ok(())
    }
    pub(super) fn value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), HashError> {
        value.serialize(&mut *self)
    }
    pub(super) fn finish(self) -> [u8; 32] {
        self.hash.finalize().into()
    }
    fn prefix(&mut self, tag: u8, len: usize) -> Result<(), HashError> {
        self.bytes(&[tag])?;
        self.bytes(&(len as u64).to_le_bytes())
    }
}

pub(super) struct Compound<'a, 'b>(&'a mut CanonicalHash<'b>);
macro_rules! scalar {
    ($name:ident, $ty:ty, $tag:expr) => {
        fn $name(self, v: $ty) -> Result<(), HashError> {
            self.bytes(&[$tag])?;
            self.bytes(&v.to_le_bytes())
        }
    };
}
impl<'a, 'b> ser::Serializer for &'a mut CanonicalHash<'b> {
    type Ok = ();
    type Error = HashError;
    type SerializeSeq = Compound<'a, 'b>;
    type SerializeTuple = Compound<'a, 'b>;
    type SerializeTupleStruct = Compound<'a, 'b>;
    type SerializeTupleVariant = Compound<'a, 'b>;
    type SerializeMap = map::MapCompound<'a, 'b>;
    type SerializeStruct = Compound<'a, 'b>;
    type SerializeStructVariant = Compound<'a, 'b>;
    fn serialize_bool(self, v: bool) -> Result<(), HashError> {
        self.bytes(&[1, u8::from(v)])
    }
    scalar!(serialize_i8, i8, 2);
    scalar!(serialize_i16, i16, 3);
    scalar!(serialize_i32, i32, 4);
    scalar!(serialize_i64, i64, 5);
    scalar!(serialize_i128, i128, 6);
    scalar!(serialize_u8, u8, 7);
    scalar!(serialize_u16, u16, 8);
    scalar!(serialize_u32, u32, 9);
    scalar!(serialize_u64, u64, 10);
    scalar!(serialize_u128, u128, 11);
    fn serialize_f32(self, v: f32) -> Result<(), HashError> {
        self.bytes(&[12])?;
        self.bytes(&v.to_bits().to_le_bytes())
    }
    fn serialize_f64(self, v: f64) -> Result<(), HashError> {
        self.bytes(&[13])?;
        self.bytes(&v.to_bits().to_le_bytes())
    }
    fn serialize_char(self, v: char) -> Result<(), HashError> {
        self.serialize_u32(v as u32)
    }
    fn serialize_str(self, v: &str) -> Result<(), HashError> {
        self.prefix(14, v.len())?;
        self.bytes(v.as_bytes())
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<(), HashError> {
        self.prefix(15, v.len())?;
        self.bytes(v)
    }
    fn serialize_none(self) -> Result<(), HashError> {
        self.bytes(&[16])
    }
    fn serialize_some<T: Serialize + ?Sized>(self, v: &T) -> Result<(), HashError> {
        self.bytes(&[17])?;
        self.value(v)
    }
    fn serialize_unit(self) -> Result<(), HashError> {
        self.bytes(&[18])
    }
    fn serialize_unit_struct(self, name: &'static str) -> Result<(), HashError> {
        self.bytes(&[19])?;
        self.value(name)
    }
    fn serialize_unit_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
    ) -> Result<(), HashError> {
        self.bytes(&[20])?;
        self.value(name)?;
        self.value(&index)?;
        self.value(variant)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        v: &T,
    ) -> Result<(), HashError> {
        self.bytes(&[21])?;
        self.value(name)?;
        self.value(v)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
        v: &T,
    ) -> Result<(), HashError> {
        self.bytes(&[22])?;
        self.value(name)?;
        self.value(&index)?;
        self.value(variant)?;
        self.value(v)
    }
    fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, HashError> {
        self.prefix(23, len.ok_or(HashError::Unsupported)?)?;
        Ok(Compound(self))
    }
    fn serialize_tuple(self, len: usize) -> Result<Self::SerializeTuple, HashError> {
        self.prefix(24, len)?;
        Ok(Compound(self))
    }
    fn serialize_tuple_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleStruct, HashError> {
        self.prefix(25, len)?;
        self.value(name)?;
        Ok(Compound(self))
    }
    fn serialize_tuple_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeTupleVariant, HashError> {
        self.prefix(26, len)?;
        self.value(name)?;
        self.value(&index)?;
        self.value(variant)?;
        Ok(Compound(self))
    }
    // Map按键/值二次摘要排序，不依赖HashMap或带tag作者字段的访问顺序。
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, HashError> {
        Ok(map::MapCompound::new(self))
    }
    fn serialize_struct(
        self,
        name: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStruct, HashError> {
        self.prefix(27, len)?;
        self.value(name)?;
        Ok(Compound(self))
    }
    fn serialize_struct_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self::SerializeStructVariant, HashError> {
        self.prefix(28, len)?;
        self.value(name)?;
        self.value(&index)?;
        self.value(variant)?;
        Ok(Compound(self))
    }
    fn is_human_readable(&self) -> bool {
        false
    }
}
macro_rules! compound {
    ($trait:ident, $method:ident) => {
        impl ser::$trait for Compound<'_, '_> {
            type Ok = ();
            type Error = HashError;
            fn $method<T: Serialize + ?Sized>(&mut self, v: &T) -> Result<(), HashError> {
                self.0.value(v)
            }
            fn end(self) -> Result<(), HashError> {
                self.0.bytes(&[255])
            }
        }
    };
}
compound!(SerializeSeq, serialize_element);
compound!(SerializeTuple, serialize_element);
compound!(SerializeTupleStruct, serialize_field);
compound!(SerializeTupleVariant, serialize_field);
macro_rules! fields {
    ($trait:ident) => {
        impl ser::$trait for Compound<'_, '_> {
            type Ok = ();
            type Error = HashError;
            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                key: &'static str,
                v: &T,
            ) -> Result<(), HashError> {
                self.0.value(key)?;
                self.0.value(v)
            }
            fn end(self) -> Result<(), HashError> {
                self.0.bytes(&[255])
            }
        }
    };
}
fields!(SerializeStruct);
fields!(SerializeStructVariant);
