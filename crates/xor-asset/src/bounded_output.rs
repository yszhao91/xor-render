//! 编码输出唯一有限 writer；包括编码器析构阶段忽略的错误，也不能发布残缺字节。
use std::io::{self, Write};

pub(crate) struct BoundedOutput {
    bytes: Vec<u8>,
    maximum: u64,
    failed: bool,
}
impl BoundedOutput {
    pub(crate) fn new(maximum: u64) -> Self {
        Self {
            bytes: Vec::new(),
            maximum,
            failed: false,
        }
    }

    /// 在编码器（包括 Drop）结束后检查粘性错误，然后移交同一份输出所有权。
    pub(crate) fn into_bytes(self) -> io::Result<Vec<u8>> {
        if self.failed {
            Err(io::Error::other("编码输出未完整写入：容量或分配失败"))
        } else {
            Ok(self.bytes)
        }
    }
}
impl Write for BoundedOutput {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let result = (|| {
            let next = self
                .bytes
                .len()
                .checked_add(buffer.len())
                .filter(|n| *n as u64 <= self.maximum)
                .ok_or_else(|| io::Error::other("编码输出超过容量"))?;
            self.bytes
                .try_reserve_exact(next - self.bytes.len())
                .map_err(io::Error::other)?;
            self.bytes.extend_from_slice(buffer);
            Ok(buffer.len())
        })();
        self.failed |= result.is_err();
        result
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
