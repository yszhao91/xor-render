//! 声明/实例覆盖共用同一有界序列准入，额外项内容不进入反序列化。
use serde::{Deserialize, Deserializer, de};
use std::{fmt, marker::PhantomData};
struct EntrySeed<T, const MAX: usize> {
    allowed: bool,
    label: &'static str,
    marker: PhantomData<T>,
}
impl<'de, T: Deserialize<'de>, const MAX: usize> de::DeserializeSeed<'de> for EntrySeed<T, MAX> {
    type Value = T;
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<T, D::Error> {
        if !self.allowed {
            return Err(de::Error::custom(format!("{}最多{MAX}项", self.label)));
        }
        T::deserialize(deserializer)
    }
}
/// 只负责有界读取；名称/类型/操作仍由各数据Owner按同一接口核验。
pub(crate) fn deserialize_bounded_entries<
    'de,
    D: Deserializer<'de>,
    T: Deserialize<'de>,
    const MAX: usize,
>(
    deserializer: D,
    label: &'static str,
) -> Result<Vec<T>, D::Error> {
    struct Visitor<T, const MAX: usize> {
        label: &'static str,
        marker: PhantomData<T>,
    }
    impl<'de, T: Deserialize<'de>, const MAX: usize> de::Visitor<'de> for Visitor<T, MAX> {
        type Value = Vec<T>;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "最多{MAX}项的{}", self.label)
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, mut sequence: A) -> Result<Vec<T>, A::Error> {
            if sequence.size_hint().is_some_and(|count| count > MAX) {
                return Err(de::Error::custom(format!("{}最多{MAX}项", self.label)));
            }
            let mut entries = Vec::with_capacity(sequence.size_hint().unwrap_or(0).min(MAX));
            while let Some(entry) = sequence.next_element_seed(EntrySeed::<T, MAX> {
                allowed: entries.len() < MAX,
                label: self.label,
                marker: PhantomData,
            })? {
                entries.push(entry);
            }
            Ok(entries)
        }
    }
    deserializer.deserialize_seq(Visitor::<T, MAX> {
        label,
        marker: PhantomData,
    })
}
