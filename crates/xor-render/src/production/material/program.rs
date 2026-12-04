//! 父实例程序覆盖只共享已验证公共程序；不存在unchecked serde或第二作者。
use std::sync::Arc;

/// None继承；Disabled显式恢复内建表面；Program完整替换。
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialProgramOverride {
    Disabled,
    Program(Arc<xor_asset::CompiledMaterialProgram>),
}
