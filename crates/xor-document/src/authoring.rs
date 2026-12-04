//! 建模作者合同与编辑工具模式分离；后缀和身份只沿唯一目录投影。
use crate::NativeKind;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// CAD共享内核承载的三类独立作者；工具切换不改变该身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CadDocumentKind {
    DirectModel,
    ParametricModel,
    Assembly,
}

impl CadDocumentKind {
    pub const fn native_kind(self) -> NativeKind {
        match self {
            Self::DirectModel => NativeKind::DirectModel,
            Self::ParametricModel => NativeKind::ParametricModel,
            Self::Assembly => NativeKind::Assembly,
        }
    }
    pub const fn from_native_kind(kind: NativeKind) -> Option<Self> {
        match kind {
            NativeKind::DirectModel => Some(Self::DirectModel),
            NativeKind::ParametricModel => Some(Self::ParametricModel),
            NativeKind::Assembly => Some(Self::Assembly),
            _ => None,
        }
    }
    pub fn for_path(path: &Path) -> Option<Self> {
        Self::from_native_kind(crate::kind_for_path(path)?)
    }
}

/// 只探测源容器，不验证/执行payload；损坏源仍应由原Schema报错。
/// 输入有界，文件I/O仍属于调用方，不使纯合同层持有文件或作者。
pub fn source_container_kind(bytes: &[u8]) -> Option<NativeKind> {
    if bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    source_container_kind_from_reader(bytes)
}

/// 流式探测在格式与类型已明确时停止，不在UI发现阶段加载/分配完整几何payload。
/// 最多扫描2MiB；只探测头，剩余内容仍须由原Reader完整校验。
pub fn source_container_kind_from_reader(reader: impl std::io::Read) -> Option<NativeKind> {
    use serde::de::{IgnoredAny, MapAccess, Visitor};
    use std::fmt;
    const PROBE_COMPLETE: &str = "xor.source-header.complete";
    struct HeaderVisitor<'a>(&'a mut Option<Option<NativeKind>>);
    impl<'de> Visitor<'de> for HeaderVisitor<'_> {
        type Value = ();
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("版本化源容器头")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<(), M::Error> {
            let mut source = false;
            let mut kind = None;
            while let Some(key) = map.next_key::<String>()? {
                match key.as_str() {
                    "format" => {
                        source = map.next_value::<String>()? == "xor-document";
                        if !source {
                            *self.0 = Some(None);
                            return Err(serde::de::Error::custom(PROBE_COMPLETE));
                        }
                    }
                    "document_type" => kind = Some(map.next_value::<NativeKind>()?),
                    _ => {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
                if source && kind.is_some() {
                    *self.0 = Some(kind);
                    return Err(serde::de::Error::custom(PROBE_COMPLETE));
                }
            }
            Ok(())
        }
    }
    let mut decoder = serde_json::Deserializer::from_reader(reader.take(2 * 1024 * 1024));
    let mut completed = None;
    // serde的map成功分支会继续校验右括号；私有停止信号避免读取正文。
    // 只有明确识别头的分支能写completed，普通解析/I/O错误不产生识别结果。
    let _ = serde::de::Deserializer::deserialize_map(&mut decoder, HeaderVisitor(&mut completed));
    completed.flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_probe_ignores_payload_but_never_claims_native_cad() {
        assert_eq!(
            source_container_kind(
                br#"{"format":"xor-document","document_type":"xor.assembly","payload": invalid"#
            ),
            Some(NativeKind::Assembly)
        );
        assert_eq!(
            source_container_kind(
                br#"{"document_type":"xor.assembly","format":"xor-document","payload":null}"#
            ),
            Some(NativeKind::Assembly)
        );
        assert_eq!(
            source_container_kind(
                br#"{"document_type":"xor.assembly","format":"xor.modeler.project","document":{}}"#
            ),
            None
        );
    }
    #[test]
    fn native_probe_stops_before_reading_large_geometry() {
        struct HeaderOnly(std::io::Cursor<&'static [u8]>);
        impl std::io::Read for HeaderOnly {
            fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
                assert!(
                    self.0.position() < self.0.get_ref().len() as u64,
                    "不得读取几何正文"
                );
                std::io::Read::read(&mut self.0, bytes)
            }
        }
        assert_eq!(
            source_container_kind_from_reader(HeaderOnly(std::io::Cursor::new(
                br#"{"format":"xor.modeler.project","#
            ))),
            None
        );
    }
}
