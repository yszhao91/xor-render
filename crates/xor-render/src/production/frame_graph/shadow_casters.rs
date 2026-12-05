//! 独立caster域的实际缓冲访问描述；不依赖主视图LOD/可见输出。
mod access;
mod api;
#[cfg(test)]
mod tests;
pub(super) use access::attach;

mod types;
pub use types::{ShadowCasterGraphBuffer, ShadowCasterGraphLayout, ShadowCasterGraphRole};
