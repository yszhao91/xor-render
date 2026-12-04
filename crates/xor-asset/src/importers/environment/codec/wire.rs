//! 明确LE整数/floatbits与严格段边界；不把任意bytes转成未对齐浮点引用。
use super::Error;

pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl<'a> Reader<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }
    pub(super) fn take(&mut self, size: u64) -> Result<&'a [u8], Error> {
        let size = usize::try_from(size).map_err(|_| Error::CapacityOverflow)?;
        let end = self
            .offset
            .checked_add(size)
            .ok_or(Error::CapacityOverflow)?;
        let bytes = self
            .bytes
            .get(self.offset..end)
            .ok_or(Error::InvalidPayload("环境载荷被截断"))?;
        self.offset = end;
        Ok(bytes)
    }
    pub(super) fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    pub(super) fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("完整u32"),
        ))
    }
    pub(super) fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("完整u64"),
        ))
    }
    pub(super) fn f64(&mut self) -> Result<f64, Error> {
        Ok(f64::from_bits(self.u64()?))
    }
    pub(super) fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }
    pub(super) fn finish(self) -> Result<(), Error> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(Error::InvalidPayload("环境载荷含尾随字节"))
        }
    }
}

pub(super) fn u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}
pub(super) fn u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}
pub(super) fn f64(out: &mut Vec<u8>, value: f64) {
    u64(out, value.to_bits());
}
pub(super) fn allocation(error: impl std::fmt::Display) -> Error {
    Error::Io(format!("环境载荷冷分配失败: {error}"))
}
