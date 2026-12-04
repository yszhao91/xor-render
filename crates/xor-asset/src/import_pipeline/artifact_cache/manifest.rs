//! 先用计数writer确定小目录长度，准入后再唯一Vec；不先序列化无界大记录。
use super::*;
use std::io::{self, Write};
struct Counter {
    bytes: u64,
    max: u64,
}
impl Write for Counter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(bytes.len() as u64)
            .filter(|n| *n <= self.max)
            .ok_or_else(|| io::Error::other("缓存manifest超额"))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
pub(super) fn encoded_len(value: &impl serde::Serialize, max: u64) -> XorResult<u64> {
    let mut writer = Counter { bytes: 0, max };
    serde_json::to_writer(&mut writer, value).map_err(fail)?;
    Ok(writer.bytes)
}
pub(super) fn encode(value: &impl serde::Serialize, length: u64) -> XorResult<Vec<u8>> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(usize::try_from(length).map_err(fail)?)
        .map_err(fail)?;
    serde_json::to_writer(&mut bytes, value).map_err(fail)?;
    if bytes.len() as u64 != length {
        return Err(fail("manifest编码长度漂移"));
    }
    Ok(bytes)
}
