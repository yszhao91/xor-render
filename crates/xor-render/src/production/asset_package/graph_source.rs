//! V24 只保存有界作者源；编译 IR 不具有可绕过验证的反序列化入口。
use super::RenderAssetPackageError as Error;
use std::io::Write;
use xor_asset::{CompiledMaterialGraph, MaterialGraph, MaterialGraphOperation};

pub(super) const MAX_GRAPH_SOURCE_BYTES: u64 = 64 * 1024;

/// 独立源上限只限制单图；全包仍共用原文本与 metadata 额度。
pub(super) fn encode(source: &MaterialGraph) -> Result<Vec<u8>, Error> {
    if source.nodes.len() > 256 || source.nodes.iter().any(|node| {
        matches!(&node.operation, MaterialGraphOperation::Swizzle { components, .. } if components.len() > 4)
    }) {
        return Err(Error::invalid("材质图", "", "作者节点或通道超过首用边界"));
    }
    let mut output = BoundedSource(Vec::new());
    serde_json::to_writer(&mut output, source).map_err(|e| Error::invalid("材质图", "", e))?;
    Ok(output.0)
}

struct BoundedSource(Vec<u8>);
impl Write for BoundedSource {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let end = self
            .0
            .len()
            .checked_add(bytes.len())
            .filter(|n| *n as u64 <= MAX_GRAPH_SOURCE_BYTES)
            .ok_or_else(|| std::io::Error::other("材质图源超过64 KiB"))?;
        self.0
            .try_reserve(end - self.0.len())
            .map_err(std::io::Error::other)?;
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// 同源作者内容与 IR 的逻辑字节；不估算分配器余量或进程峰值。
pub(super) fn retained_bytes(graph: &CompiledMaterialGraph) -> Result<u64, Error> {
    let source = graph.author_graph();
    let nodes = (source.nodes.len() as u64)
        .checked_mul(std::mem::size_of::<xor_asset::MaterialGraphNode>() as u64)
        .ok_or_else(|| Error::invalid("材质图", "", "节点容量溢出"))?;
    let swizzles = source.nodes.iter().try_fold(0u64, |total, node| {
        let count = match &node.operation {
            MaterialGraphOperation::Swizzle { components, .. } => components.len() as u64,
            _ => 0,
        };
        total
            .checked_add(count)
            .ok_or_else(|| Error::invalid("材质图", "", "通道容量溢出"))
    })?;
    // 两个共享 Arc 的强弱计数进入逻辑费用，不估算分配器或进程峰值。
    graph
        .logical_bytes()
        .checked_add(nodes)
        .and_then(|n| n.checked_add(swizzles))
        .and_then(|n| n.checked_add(std::mem::size_of::<MaterialGraph>() as u64))
        .and_then(|n| n.checked_add(4 * std::mem::size_of::<usize>() as u64))
        .ok_or_else(|| Error::invalid("材质图", "", "联合容量溢出"))
}
