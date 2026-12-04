//! 在serde创建下一大目录之前限制条目数量；不构造JSON Value副本。
use super::{Blob, Entry};
use serde::{
    de::{Error, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use std::{fmt, marker::PhantomData};
fn bounded<'de, D, T>(deserializer: D, max: usize) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Limited<T> {
        max: usize,
        marker: PhantomData<T>,
    }
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Limited<T> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("有界产物目录")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<T>, A::Error> {
            let mut rows = Vec::new();
            while let Some(row) = seq.next_element()? {
                if rows.len() == self.max {
                    return Err(A::Error::custom("产物目录计数超额"));
                }
                rows.try_reserve(1).map_err(A::Error::custom)?;
                rows.push(row);
            }
            Ok(rows)
        }
    }
    deserializer.deserialize_seq(Limited {
        max,
        marker: PhantomData,
    })
}
pub(super) fn entries<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Entry>, D::Error> {
    bounded(d, 100_000)
}
pub(super) fn blobs<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Blob>, D::Error> {
    bounded(d, super::super::MAX_TEXTURE_ROLES_PER_SOURCE + 1)
}
