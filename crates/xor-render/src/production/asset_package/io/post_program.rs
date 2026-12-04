//! 当前包同一材质program用途；有界记录/原Module共同复验，不解码IR或重读项目源。
use super::{Error, Reader, Writer};
use crate::production::asset_package::error::{add, limit};
use std::sync::Arc;
use xor_asset::PostProcessMaterialProgram as Program;
impl Reader<'_> {
    pub(in crate::production::asset_package) fn post_process_program(
        &mut self,
    ) -> Result<Arc<Program>, Error> {
        let count = u64::from(self.u32()?);
        limit(
            "ScenePost记录字节",
            count,
            xor_asset::MAX_POST_PROCESS_PROGRAM_BYTES as u64,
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
        let working = Program::compile_working_bytes()
            .checked_add(count.saturating_mul(32))
            .ok_or_else(|| Error::invalid("ScenePost", "", "冷工作容量溢出"))?;
        limit("ScenePost解析/共同Module冷工作", working, remaining)?;
        let p = Program::from_package_bytes(self.take(count as usize)?)
            .map_err(|e| Error::invalid("ScenePost程序", "", e))?;
        let retained = p
            .logical_bytes()
            .checked_add(
                (std::mem::size_of::<xor_asset::ReadyMaterialProgram>()
                    + 2 * std::mem::size_of::<usize>()) as u64,
            )
            .ok_or_else(|| Error::invalid("ScenePost", "", "产物容量溢出"))?;
        add(
            "解码载荷与ScenePost",
            &mut self.program_payload,
            retained,
            self.limits.max_decoded_payload_bytes,
        )?;
        Ok(Arc::new(p))
    }
}
impl Writer {
    pub(in crate::production::asset_package) fn post_process_program(
        &mut self,
        p: &Program,
    ) -> Result<(), Error> {
        let bytes = p
            .to_package_bytes()
            .map_err(|e| Error::invalid("ScenePost", "", e))?;
        self.u32(u32::try_from(bytes.len()).map_err(|_| Error::AllocationFailed)?)?;
        self.bytes(&bytes)
    }
}
