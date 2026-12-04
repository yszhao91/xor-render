//! 冷图源在读取大银行之前验证，保持原 Reader 全包文本与载荷额度。
use super::{Error, Reader, Writer};
use crate::production::asset_package::{
    error::{add, limit},
    graph_source,
};
use std::sync::Arc;
use xor_asset::{CompiledMaterialGraph, MaterialGraph, MaterialGraphLimits};

impl Reader<'_> {
    pub(in crate::production::asset_package) fn seed_program_payload(&mut self, bank_bytes: u64) {
        self.program_payload = bank_bytes;
    }
    pub(in crate::production::asset_package) fn program_payload(&self) -> u64 {
        self.program_payload
    }
    pub(in crate::production::asset_package) fn material_graph(
        &mut self,
    ) -> Result<Arc<CompiledMaterialGraph>, Error> {
        let count = self.u32()? as u64;
        limit(
            "单材质图源字节",
            count,
            graph_source::MAX_GRAPH_SOURCE_BYTES,
        )?;
        add(
            "全部字符串字节",
            &mut self.strings,
            count,
            self.limits.max_total_string_bytes,
        )?;
        let remaining = self
            .limits
            .max_decoded_payload_bytes
            .saturating_sub(self.program_payload);
        // 解析暂存也不能跨越剩余冷容量；serde 节点/通道各有硬上限。
        limit("材质图冷解析工作", count, remaining)?;
        let source: MaterialGraph = serde_json::from_slice(self.take(count as usize)?)
            .map_err(|e| Error::invalid("材质图", "", e))?;
        let compiled = xor_asset::compile_shared_material_graph(
            Arc::new(source),
            MaterialGraphLimits {
                max_working_bytes: remaining,
                ..Default::default()
            },
        )
        .map_err(|e| Error::invalid("材质图", "", e))?;
        add(
            "解码载荷与材质图",
            &mut self.program_payload,
            graph_source::retained_bytes(&compiled)?,
            self.limits.max_decoded_payload_bytes,
        )?;
        Ok(Arc::new(compiled))
    }
}

impl Writer {
    pub(in crate::production::asset_package) fn material_graph(
        &mut self,
        graph: &CompiledMaterialGraph,
    ) -> Result<(), Error> {
        let source = graph_source::encode(graph.author_graph())?;
        self.u32(source.len() as u32)?;
        self.bytes(&source)
    }
}
