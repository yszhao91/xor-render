//! V35仅保存公共程序作者Artifact；Graph仍由原V24 helper编码，IR从不反序列化。
use super::{graph_source, RenderAssetPackageError as Error};
use xor_asset::CompiledMaterialProgram;

// 64KiB原生UTF-8源码即使全部JSON转义仍有界；ABI由公共编译器固定验证。
pub(super) const MAX_NATIVE_ARTIFACT_BYTES: u64 = 512 * 1024;

pub(super) fn wrapper_bytes() -> u64 {
    (std::mem::size_of::<CompiledMaterialProgram>() + 2 * std::mem::size_of::<usize>()) as u64
}

pub(super) fn encode_native(program: &CompiledMaterialProgram) -> Result<Vec<u8>, Error> {
    if program.as_wgsl().is_none() {
        return Err(Error::invalid("材质程序", "", "Native标签不能保存Graph"));
    }
    let bytes = serde_json::to_vec(&program.artifact())
        .map_err(|e| Error::invalid("原生材质程序", "", e))?;
    super::error::limit(
        "原生程序Artifact字节",
        bytes.len() as u64,
        MAX_NATIVE_ARTIFACT_BYTES,
    )?;
    Ok(bytes)
}

pub(super) fn retained_bytes(program: &CompiledMaterialProgram) -> Result<u64, Error> {
    let bytes = if let Some(graph) = program.as_graph() {
        graph_source::retained_bytes(graph)?
    } else {
        program.logical_bytes()
    };
    bytes
        .checked_add(wrapper_bytes())
        .ok_or_else(|| Error::invalid("材质程序", "", "程序容量溢出"))
}

pub(super) fn source_bytes(program: &CompiledMaterialProgram) -> Result<u64, Error> {
    if let Some(graph) = program.as_graph() {
        Ok(graph_source::encode(graph.author_graph())?.len() as u64)
    } else {
        Ok(encode_native(program)?.len() as u64)
    }
}

/// 外层用途Arc的真实包装容量；实例Surface覆盖不持有此包装，不能重复收费。
pub(super) fn ready_wrapper_bytes() -> u64 {
    (std::mem::size_of::<xor_asset::ReadyMaterialProgram>() + 2 * std::mem::size_of::<usize>())
        as u64
}
