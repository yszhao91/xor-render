//! 有界、同层名字唯一的操作序列；通用有界解码复用接口Owner，不再实现另一遍。
use super::{MaterialParameterBindingError as Error, MaterialParameterOverride as Operation};
use crate::parameter_interface::{MAX_MATERIAL_PARAMETERS, deserialize_bounded_entries};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterialParameterOverrides(Box<[Operation]>);

impl MaterialParameterOverrides {
    /// 所有Rust/serde调用者进入同一验证；无重复名、未验证数值或多余capacity。
    pub fn new(operations: Vec<Operation>) -> Result<Self, Error> {
        if operations.len() > MAX_MATERIAL_PARAMETERS {
            return Err(Error::TooManyOverrides {
                count: operations.len(),
            });
        }
        let mut names = BTreeSet::new();
        for operation in &operations {
            operation.validate()?;
            if !names.insert(operation.name()) {
                return Err(Error::DuplicateOverride {
                    name: operation.name().into(),
                });
            }
        }
        Ok(Self(operations.into_boxed_slice()))
    }
    pub fn operations(&self) -> &[Operation] {
        &self.0
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// 只计操作序列和外名拥有的堆载荷；持有本值的内联结构由调用方计费。
    pub fn logical_bytes(&self) -> usize {
        std::mem::size_of_val(self.0.as_ref())
            + self.0.iter().map(|entry| entry.name().len()).sum::<usize>()
    }
}

impl Serialize for MaterialParameterOverrides {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.operations().serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for MaterialParameterOverrides {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let operations = deserialize_bounded_entries::<D, Operation, MAX_MATERIAL_PARAMETERS>(
            deserializer,
            "参数覆盖",
        )?;
        Self::new(operations).map_err(de::Error::custom)
    }
}
