//! 探测头与实际解码头共存计两H；48WH像素包络、原同步路径和radiance解释不变。
use super::{
    decode, header, EnvironmentImportContext, EnvironmentImportError, EnvironmentImportProbe,
    EnvironmentImportSettings, EnvironmentImporter, EnvironmentPayload,
};
use std::io::{Cursor, Seek, SeekFrom};

impl EnvironmentImporter {
    /// 消费同一File的探测所有者；整文件读取前先准入，读回后核对原头再解码。
    /// 同长像素并发改写无法视为原子文件快照，调用者不得据此宣称源不可变。
    pub fn load_probed_payload(
        mut probe: EnvironmentImportProbe,
        _settings: &EnvironmentImportSettings,
        context: &EnvironmentImportContext,
    ) -> Result<EnvironmentPayload, EnvironmentImportError> {
        let file_bytes = probe.file_bytes();
        if probe.file.metadata()?.len() != file_bytes {
            return Err(EnvironmentImportError::Io("HDR文件在探测后改变长度".into()));
        }
        let retained_source_bytes = context
            .retained_source_bytes
            .checked_add(probe.header_allowance_bytes())
            .ok_or(EnvironmentImportError::CapacityOverflow)?;
        let decode_context = EnvironmentImportContext {
            retained_source_bytes,
            ..*context
        };
        decode_context.admitted_peak_bytes(probe.width(), probe.height(), file_bytes)?;
        probe.file.seek(SeekFrom::Start(0))?;
        let encoded = decode::read_encoded_file(&mut probe.file, file_bytes, &decode_context)?;
        if probe.file.metadata()?.len() != file_bytes {
            return Err(EnvironmentImportError::Io("HDR文件在读取后改变长度".into()));
        }
        let actual = header::read(&mut Cursor::new(&encoded), &decode_context)?;
        if actual.width != probe.width()
            || actual.height != probe.height()
            || actual.metadata != probe.header.metadata
            || actual.canonical != probe.header.canonical
            || actual.raw_bytes != probe.header.raw_bytes
        {
            return Err(EnvironmentImportError::InvalidHeader(
                "HDR文件探测头与读回头不一致",
            ));
        }
        // 与from_bytes共享同一严格decoder与逐分量输出，不增加同步头解析次数。
        decode::decode_header(&encoded, actual)
    }
}
