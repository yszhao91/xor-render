//! 原生源字符串在复制到Arc前限额；包/Importer仍须先限制整个wire及联合解析额度。
use serde::{
    Deserializer,
    de::{Error, Visitor},
};
use std::sync::Arc;

pub(super) fn bounded<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Arc<str>, D::Error> {
    struct Source;
    impl Visitor<'_> for Source {
        type Value = Arc<str>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(
                f,
                "不超过{}个UTF-8字节的原生WGSL源",
                crate::native_wgsl::MAX_SOURCE_BYTES
            )
        }
        fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
            if value.len() > crate::native_wgsl::MAX_SOURCE_BYTES {
                return Err(E::custom("原生WGSL作者源码超过64KiB"));
            }
            Ok(Arc::from(value))
        }
    }
    deserializer.deserialize_str(Source)
}
