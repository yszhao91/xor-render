//! 原Importer的有限输入视图；不解码、不持来源缓存、不扩大既有预算。
use std::io::{self, Read, Seek, SeekFrom};

pub(super) struct SourceReader<R> {
    inner: R,
    extent: u64,
    position: u64,
    failed: bool,
}

impl<R: Read + Seek> SourceReader<R> {
    pub(super) fn new(mut inner: R, extent: u64, limit: u64) -> io::Result<Self> {
        if extent > limit {
            return Err(invalid("纹理压缩源超过working额度，未进入decoder"));
        }
        inner.seek(SeekFrom::Start(0))?;
        Ok(Self {
            inner,
            extent,
            position: 0,
            failed: false,
        })
    }

    /// decoder释放借用后再核原输入长度；这不是连续快照或内容摘要。
    pub(super) fn finish(&mut self) -> io::Result<()> {
        self.ensure_open()?;
        let extent = match self.inner.seek(SeekFrom::End(0)) {
            Ok(extent) => extent,
            Err(error) => {
                self.failed = true;
                return Err(error);
            }
        };
        if let Err(error) = self.inner.seek(SeekFrom::Start(self.position)) {
            self.failed = true;
            return Err(error);
        }
        if extent != self.extent {
            self.failed = true;
            return Err(invalid("纹理压缩源解码期间长度变化，请重试"));
        }
        Ok(())
    }

    fn ensure_open(&self) -> io::Result<()> {
        if self.failed {
            Err(invalid("纹理压缩源先前读取失败，不能继续解码"))
        } else {
            Ok(())
        }
    }
}

impl<R: Read + Seek> Read for SourceReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        self.ensure_open()?;
        let remaining = self.extent - self.position;
        if remaining == 0 {
            // 多一个字节只进栈探针，绝不交给decoder Vec或扩大源资格。
            let mut extra = [0];
            return match self.inner.read(&mut extra) {
                Ok(0) => Ok(0),
                Ok(_) => {
                    self.failed = true;
                    Err(invalid("纹理压缩源读取期间增长，请重试"))
                }
                Err(error) => {
                    if error.kind() != io::ErrorKind::Interrupted {
                        self.failed = true;
                    }
                    Err(error)
                }
            };
        }
        let count = buffer
            .len()
            .min(usize::try_from(remaining).unwrap_or(usize::MAX));
        match self.inner.read(&mut buffer[..count]) {
            Ok(0) => {
                self.failed = true;
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "纹理压缩源读取期间缩短，请重试",
                ))
            }
            Ok(count) => {
                self.position += count as u64;
                Ok(count)
            }
            Err(error) => {
                if error.kind() != io::ErrorKind::Interrupted {
                    self.failed = true;
                }
                Err(error)
            }
        }
    }
}

impl<R: Read + Seek> Seek for SourceReader<R> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.ensure_open()?;
        let next = match from {
            SeekFrom::Start(value) => i128::from(value),
            SeekFrom::Current(offset) => i128::from(self.position) + i128::from(offset),
            SeekFrom::End(offset) => i128::from(self.extent) + i128::from(offset),
        };
        if next < 0 || next > i128::from(self.extent) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "纹理压缩源Seek超出已准入区间",
            ));
        }
        let next = u64::try_from(next).map_err(|_| invalid("纹理压缩源Seek溢出"))?;
        match self.inner.seek(SeekFrom::Start(next)) {
            Ok(actual) if actual == next => {
                self.position = actual;
                Ok(actual)
            }
            Ok(_) => {
                self.failed = true;
                Err(invalid("纹理压缩源Seek位置不符"))
            }
            Err(error) => {
                self.failed = true;
                Err(error)
            }
        }
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn reader() -> SourceReader<Cursor<Vec<u8>>> {
        SourceReader::new(Cursor::new(b"abcdef".to_vec()), 6, 6).unwrap()
    }
    #[test]
    fn compressed_source_limit_is_checked_before_any_content_read() {
        struct Unreadable;
        impl Read for Unreadable {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                panic!("不得读取内容")
            }
        }
        impl Seek for Unreadable {
            fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
                panic!("超限不得Seek")
            }
        }
        let error = SourceReader::new(Unreadable, 7, 6).err().unwrap();
        assert!(error.to_string().contains("压缩源超过working"));
    }
    #[test]
    fn compressed_source_read_seek_and_exact_eof_preserve_bytes() {
        let mut r = reader();
        let mut pair = [0; 2];
        r.read_exact(&mut pair).unwrap();
        assert_eq!(&pair, b"ab");
        assert_eq!(r.seek(SeekFrom::Current(2)).unwrap(), 4);
        assert_eq!(r.seek(SeekFrom::End(-1)).unwrap(), 5);
        r.read_exact(&mut pair[..1]).unwrap();
        assert_eq!(pair[0], b'f');
        assert_eq!(r.read(&mut pair).unwrap(), 0);
        r.seek(SeekFrom::Start(0)).unwrap();
        let mut all = Vec::new();
        r.read_to_end(&mut all).unwrap();
        assert_eq!(all, b"abcdef");
        r.finish().unwrap();
    }
    #[test]
    fn compressed_source_invalid_seek_does_not_move_original_position() {
        let mut r = reader();
        r.seek(SeekFrom::Start(2)).unwrap();
        for seek in [
            SeekFrom::Start(u64::MAX),
            SeekFrom::Current(i64::MIN),
            SeekFrom::End(i64::MAX),
        ] {
            assert_eq!(
                r.seek(seek).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
            assert_eq!(r.stream_position().unwrap(), 2);
        }
    }
    #[test]
    fn compressed_source_growth_never_enters_output_or_reuses_failed_reader() {
        let mut r = reader();
        r.inner.get_mut().push(b'g');
        let mut all = Vec::new();
        assert_eq!(
            r.read_to_end(&mut all).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(all, b"abcdef");
        assert!(r.seek(SeekFrom::Start(0)).is_err());
        assert!(r.finish().is_err());
    }
    #[test]
    fn compressed_source_shrink_is_not_successful_prefix() {
        let mut r = reader();
        r.inner.get_mut().truncate(2);
        assert_eq!(
            r.read_to_end(&mut Vec::new()).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert!(r.finish().is_err());
    }
    #[test]
    fn compressed_source_finish_detects_growth_after_codec_stopped_early() {
        let mut r = reader();
        let mut byte = [0];
        r.read_exact(&mut byte).unwrap();
        r.inner.get_mut().push(b'g');
        assert!(r.finish().is_err());
        assert_eq!(r.inner.position(), 1);
    }
}
