//! 只验证IR链接可行性，不是生产Surface或GPU准入；不使用WGSL writer。
mod adapter;
mod gpu;
mod positive;
mod rejection;

use crate::shader_module::{
    ShaderModuleDiagnostic, ShaderModuleDiagnosticKind as Kind, ShaderModuleLimits,
};
pub(crate) use adapter::linked_probe;
type Result<T> = std::result::Result<T, ShaderModuleDiagnostic>;
pub(super) const AUTHOR: &str = include_str!("surface_link_probe/author.wgsl");
pub(super) const HOST: &str = include_str!("surface_link_probe/host.wgsl");
const BRIDGE: &str = "author_bridge";
const EXPORT: &str = "authored_value";
