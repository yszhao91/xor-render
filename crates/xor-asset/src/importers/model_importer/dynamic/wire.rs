//! Model9动态独立bank；借用键值预检先于大型动画Vec构造。
use super::*;
mod read;
mod reader;
mod write;
pub(in crate::importers::model_importer) use read::{plan, DynamicReadPlan};
pub(in crate::importers::model_importer) use write::{append, byte_len};
const MAGIC: &[u8; 8] = b"XORDYN01";
const MORPH_MAGIC: &[u8; 8] = b"XORDYN02";
pub(in crate::importers::model_importer) fn has_morph(scene: &ModelDynamicScene) -> bool {
    scene.nodes.iter().any(|n| !n.morph_weights.is_empty())
}

/// wire与有界小图/预检临时目录峰值共同准入；encode与read使用同门。
pub(in crate::importers::model_importer) fn preflight_capacity(
    bytes: u64,
    nodes: u64,
    skins: u64,
) -> XorResult<u64> {
    bytes
        .checked_mul(4)
        .and_then(|n| {
            nodes
                .checked_mul(std::mem::size_of::<ModelDynamicNode>() as u64)
                .and_then(|b| n.checked_add(b))
        })
        .and_then(|n| {
            skins
                .checked_mul(std::mem::size_of::<ModelSkin>() as u64)
                .and_then(|b| n.checked_add(b))
        })
        .ok_or_else(source::budget_error)
}
