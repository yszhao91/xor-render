use xor_base::{XorError, XorResult};
/// 大字节copy先fallible准入；Vec→Arc短暂双份由13联合peak单独计入。
pub(in crate::importers) fn copy_arc(bytes: &[u8]) -> XorResult<std::sync::Arc<[u8]>> {
    let mut copy = Vec::new();
    copy.try_reserve_exact(bytes.len())
        .map_err(|e| XorError::message(format!("纹理decode字节分配失败:{e}")))?;
    copy.extend_from_slice(bytes);
    Ok(std::sync::Arc::from(copy))
}
pub(in crate::importers) struct Cursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl<'a> Cursor<'a> {
    pub(in crate::importers) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }
    pub(in crate::importers) fn take(&mut self, len: usize) -> XorResult<&'a [u8]> {
        let end = self
            .offset
            .checked_add(len)
            .filter(|n| *n <= self.bytes.len())
            .ok_or_else(|| XorError::message("纹理载荷被截断"))?;
        let result = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(result)
    }
    pub(in crate::importers) fn u8(&mut self) -> XorResult<u8> {
        Ok(self.take(1)?[0])
    }
    pub(in crate::importers) fn u16(&mut self) -> XorResult<u16> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("固定长度"),
        ))
    }
    pub(in crate::importers) fn u32(&mut self) -> XorResult<u32> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("固定长度"),
        ))
    }
    pub(in crate::importers) fn u64(&mut self) -> XorResult<u64> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("固定长度"),
        ))
    }
    pub(in crate::importers) fn digest(&mut self) -> XorResult<[u8; 32]> {
        Ok(self.take(32)?.try_into().expect("固定长度"))
    }
    pub(in crate::importers) fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }
}
