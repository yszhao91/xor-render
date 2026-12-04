//! V35命名覆盖沿唯一有界serde合同；先限wire工作/全包文本，再分配解析。
use super::{Error, Reader, Writer};
use crate::production::asset_package::error::{add, limit};
use xor_xsl::{MAX_SERIALIZED_MATERIAL_PARAMETER_OVERRIDES_BYTES, MaterialParameterOverrides};
impl Reader<'_> {
    pub(in crate::production::asset_package) fn named_overrides(
        &mut self,
    ) -> Result<MaterialParameterOverrides, Error> {
        let count = self.u32()? as usize;
        if count == 0 {
            return Ok(Default::default());
        }
        limit(
            "命名覆盖wire字节",
            count as u64,
            MAX_SERIALIZED_MATERIAL_PARAMETER_OVERRIDES_BYTES as u64,
        )?;
        self.account_string_bytes(count)?;
        let remaining = self
            .limits
            .max_decoded_payload_bytes
            .saturating_sub(self.program_payload);
        limit("命名覆盖冷解析工作", count as u64, remaining)?;
        let value: MaterialParameterOverrides = serde_json::from_slice(self.take(count)?)
            .map_err(|e| Error::invalid("命名覆盖", "", e))?;
        add(
            "命名覆盖解码载荷",
            &mut self.program_payload,
            value.logical_bytes() as u64,
            self.limits.max_decoded_payload_bytes,
        )?;
        Ok(value)
    }
}
impl Writer {
    pub(in crate::production::asset_package) fn named_overrides(
        &mut self,
        value: &MaterialParameterOverrides,
    ) -> Result<(), Error> {
        if value.is_empty() {
            return self.u32(0);
        }
        let bytes = serde_json::to_vec(value).map_err(|e| Error::invalid("命名覆盖", "", e))?;
        limit(
            "命名覆盖wire字节",
            bytes.len() as u64,
            MAX_SERIALIZED_MATERIAL_PARAMETER_OVERRIDES_BYTES as u64,
        )?;
        self.u32(bytes.len() as u32)?;
        self.bytes(&bytes)
    }
}
