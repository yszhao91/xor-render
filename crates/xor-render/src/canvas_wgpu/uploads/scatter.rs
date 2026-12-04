//! 通用字段更新的打包散射与帧寿命；对象身份/去重由调用方预检。
mod encoding;
mod packet;
mod pipeline;
mod resources;
#[cfg(test)]
mod tests;

pub(super) use encoding::ScatterCommand;
pub(super) use pipeline::ScatterEngine;
pub(super) use resources::{PatchChunk, RetiredPatch};
