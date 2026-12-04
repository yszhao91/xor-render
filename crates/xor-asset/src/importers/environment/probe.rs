//! 探测仅保留同一个文件句柄和有限头，不能把路径/mtime当成不可变像素。
use super::{
    decode, header, EnvironmentImportContext, EnvironmentImportError, EnvironmentImportSettings,
    EnvironmentImporter,
};
use std::{fmt, fs::File, path::Path};

/// 有限HDR头的独占所有者；不向调用者暴露File或可变头/像素。
pub struct EnvironmentImportProbe {
    pub(super) file: File,
    pub(super) header: header::Header,
    file_bytes: u64,
    header_allowance_bytes: u64,
}
impl EnvironmentImportProbe {
    pub fn width(&self) -> u32 {
        self.header.width
    }
    pub fn height(&self) -> u32 {
        self.header.height
    }
    pub fn file_bytes(&self) -> u64 {
        self.file_bytes
    }
    pub fn header_allowance_bytes(&self) -> u64 {
        self.header_allowance_bytes
    }
}
impl fmt::Debug for EnvironmentImportProbe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnvironmentImportProbe")
            .field("width", &self.width())
            .field("height", &self.height())
            .field("file_bytes", &self.file_bytes())
            .finish_non_exhaustive()
    }
}
impl EnvironmentImporter {
    /// 只读受限头和分辨率，不读取或创建整文件/像素向量。
    pub fn probe(
        path: &Path,
        _settings: &EnvironmentImportSettings,
        context: &EnvironmentImportContext,
    ) -> Result<EnvironmentImportProbe, EnvironmentImportError> {
        decode::validate_path(path)?;
        let mut file = File::open(path)?;
        let file_bytes = file.metadata()?.len();
        // 探测只需要H，不预留尚不存在的压缩F/像素；文件尺寸上限仍先检查。
        super::context::check("HDR源文件", file_bytes, context.max_file_bytes)?;
        let header_allowance_bytes = context.header_allowance_bytes()?;
        let peak = header_allowance_bytes
            .checked_add(context.retained_source_bytes)
            .ok_or(EnvironmentImportError::CapacityOverflow)?;
        super::context::check("HDR探测头部CPU额度", peak, context.max_cpu_peak_bytes)?;
        let header = header::read(&mut file, context)?;
        if file.metadata()?.len() != file_bytes {
            return Err(EnvironmentImportError::Io(
                "HDR文件在探测期间改变长度".into(),
            ));
        }
        Ok(EnvironmentImportProbe {
            file,
            header,
            file_bytes,
            header_allowance_bytes,
        })
    }
}
