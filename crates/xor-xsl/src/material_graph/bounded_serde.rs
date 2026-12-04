//! 流式序列预限：拒绝超额元素时不先构造大型节点或通道Vec。
use super::MaterialGraphNode;
use serde::{
    Deserialize, Deserializer,
    de::{Error, IgnoredAny, SeqAccess, Visitor},
};
use std::marker::PhantomData;

struct Bounded<T, const LIMIT: usize>(PhantomData<T>);
impl<'de, T: Deserialize<'de>, const LIMIT: usize> Visitor<'de> for Bounded<T, LIMIT> {
    type Value = Vec<T>;
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(formatter, "最多{LIMIT}个元素的材质图序列")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Self::Value, A::Error> {
        if sequence.size_hint().is_some_and(|count| count > LIMIT) {
            return Err(A::Error::custom("作者材质图序列超额"));
        }
        let mut output = Vec::with_capacity(sequence.size_hint().unwrap_or(0).min(LIMIT));
        while output.len() < LIMIT {
            match sequence.next_element()? {
                Some(value) => output.push(value),
                None => return Ok(output),
            }
        }
        if sequence.next_element::<IgnoredAny>()?.is_some() {
            return Err(A::Error::custom("作者材质图序列超额"));
        }
        Ok(output)
    }
}

pub(super) fn nodes<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<MaterialGraphNode>, D::Error> {
    deserializer.deserialize_seq(Bounded::<MaterialGraphNode, 256>(PhantomData))
}
pub(super) fn components<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
    deserializer.deserialize_seq(Bounded::<u8, 4>(PhantomData))
}
