//! 原生源先按公共编译形状和全包余额准入，之后只调用同一Artifact编译入口。
use super::{Error, Reader, Writer};
use crate::production::asset_package::{
    error::{add, limit},
    program_source,
};
use std::sync::Arc;
use xor_asset::{CompiledMaterialProgram, MaterialProgramArtifact};

impl Reader<'_> {
    /// 当前材质记录的用途Arc与冷编译共享包余额，先记入才能检查联合准入。
    pub(in crate::production::asset_package) fn reserve_ready_surface_program(
        &mut self,
    ) -> Result<(), Error> {
        add(
            "材质用途包装",
            &mut self.program_payload,
            program_source::ready_wrapper_bytes(),
            self.limits.max_decoded_payload_bytes,
        )
    }
    pub(in crate::production::asset_package) fn graph_program(
        &mut self,
    ) -> Result<Arc<CompiledMaterialProgram>, Error> {
        add(
            "材质程序包装",
            &mut self.program_payload,
            program_source::wrapper_bytes(),
            self.limits.max_decoded_payload_bytes,
        )?;
        let graph = self.material_graph()?;
        Ok(CompiledMaterialProgram::from_graph(graph))
    }
    pub(in crate::production::asset_package) fn native_program(
        &mut self,
    ) -> Result<Arc<CompiledMaterialProgram>, Error> {
        let count = u64::from(self.u32()?);
        limit(
            "原生Artifact字节",
            count,
            program_source::MAX_NATIVE_ARTIFACT_BYTES,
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
        let working =
            xor_xsl::native_wgsl::compile_working_bytes(xor_xsl::native_wgsl::MAX_SOURCE_BYTES)
                .map_err(|e| Error::invalid("原生材质程序", "", e))?;
        let joint = working
            .checked_add(count)
            .ok_or_else(|| Error::invalid("原生材质程序", "", "冷解析容量溢出"))?;
        limit("原生材质冷编译工作", joint, remaining)?;
        let artifact: MaterialProgramArtifact = serde_json::from_slice(self.take(count as usize)?)
            .map_err(|e| Error::invalid("原生材质Artifact", "", e))?;
        if !matches!(artifact, MaterialProgramArtifact::Wgsl { .. }) {
            return Err(Error::invalid(
                "原生材质程序",
                "",
                "Native标签的Artifact类型不是Wgsl",
            ));
        }
        let program = xor_asset::compile_material_program(&artifact, "runtime-package.wgsl")
            .map_err(|e| Error::invalid("原生材质程序", "", e))?;
        add(
            "解码载荷与材质程序",
            &mut self.program_payload,
            program_source::retained_bytes(&program)?,
            self.limits.max_decoded_payload_bytes,
        )?;
        Ok(program)
    }
}
impl Writer {
    pub(in crate::production::asset_package) fn native_program(
        &mut self,
        program: &CompiledMaterialProgram,
    ) -> Result<(), Error> {
        let bytes = program_source::encode_native(program)?;
        self.u32(u32::try_from(bytes.len()).map_err(|_| Error::AllocationFailed)?)?;
        self.bytes(&bytes)
    }
}
