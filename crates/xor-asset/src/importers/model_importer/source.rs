//! 主文件与实际使用的外来源只捕获一次；解码和证明共用这些字节。
use super::*;
use crate::import_pipeline::{ImportedSourceDependency, ImportedSourceProof};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::PathBuf,
};
mod capacity;
mod files;
mod parser;
pub(super) mod prototype;
mod uri;
mod validation;
use files::{checked_path, read};
pub(super) struct ParsedSource {
    pub gltf: gltf::Gltf,
    pub json: serde_json::Value,
}
pub(super) struct CapturedSource {
    // 内存入口没有文件根，也不能签发文件来源证明。
    origin: Option<(PathBuf, PathBuf)>,
    main: Vec<u8>,
    external: BTreeMap<PathBuf, Vec<u8>>,
    bytes: u64,
    extra_live: u64,
    pub limits: ModelImportLimits,
}
impl CapturedSource {
    pub fn new(path: &Path, root: Option<&Path>, limits: ModelImportLimits) -> XorResult<Self> {
        let root = root
            .unwrap_or_else(|| {
                path.parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."))
            })
            .canonicalize()
            .map_err(io_error)?;
        let path = checked_path(&root, path)?;
        let main = read(&path, limits.max_source_bytes.min(limits.max_working_bytes))?;
        let bytes = main.len() as u64;
        Ok(Self {
            origin: Some((root, path)),
            main,
            external: BTreeMap::new(),
            bytes,
            extra_live: 0,
            limits,
        })
    }
    pub fn glb(main: Vec<u8>, limits: ModelImportLimits) -> XorResult<Self> {
        if !main.starts_with(b"glTF") {
            return Err(XorError::message("内存模型须为 GLB"));
        }
        let bytes = main.len() as u64;
        if bytes > limits.max_source_bytes.min(limits.max_working_bytes) {
            return Err(budget_error());
        }
        Ok(Self {
            origin: None,
            main,
            external: BTreeMap::new(),
            bytes,
            extra_live: 0,
            limits,
        })
    }

    /// 复用经原解析器验证的 GLB 目录，禁止回到文件系统寻找缺失的依赖。
    pub fn check_embedded(
        &self,
        parsed: &ParsedSource,
        ranges: Option<&[std::ops::Range<usize>]>,
    ) -> XorResult<()> {
        if self.origin.is_some() {
            return Ok(());
        }
        let document = &parsed.gltf.document;
        if document.buffers().len() != 1
            || document
                .buffers()
                .any(|b| !matches!(b.source(), gltf::buffer::Source::Bin))
            || parsed.gltf.blob.is_none()
            || ranges.is_some_and(|r| r.len() != document.images().len())
        {
            return Err(XorError::message(
                "内存 GLB 需要单个 BIN 且影像数与来源一致",
            ));
        }
        // parse 已核对 GLB 头与 JSON 长度。BIN 数据起点还需跳过 8 字节分块头。
        let offset = 28usize
            .checked_add(
                u32::from_le_bytes(self.main[12..16].try_into().expect("已核对 GLB 头")) as usize,
            )
            .ok_or_else(budget_error)?;
        if self.main.get(offset - 4..offset) != Some(b"BIN\0") {
            return Err(XorError::message("内存 GLB 的 JSON 后缺少 BIN"));
        }
        for image in document.images() {
            let gltf::image::Source::View { view, .. } = image.source() else {
                return Err(XorError::message("内存 GLB 禁止外部影像 URI"));
            };
            let start = offset.checked_add(view.offset()).ok_or_else(budget_error)?;
            let end = start.checked_add(view.length()).ok_or_else(budget_error)?;
            if end > self.main.len() || ranges.is_some_and(|r| r[image.index()] != (start..end)) {
                return Err(XorError::message("内存 GLB 影像范围与 bufferView 不符"));
            }
        }
        Ok(())
    }

    pub fn buffers(
        &mut self,
        parsed: &gltf::Gltf,
        used: &BTreeSet<usize>,
    ) -> XorResult<Vec<gltf::buffer::Data>> {
        self.retain(parsed.blob.as_ref().map_or(0, |b| b.len() as u64))?;
        let mut result = Vec::with_capacity(parsed.document.buffers().len());
        for buffer in parsed.document.buffers() {
            if !used.contains(&buffer.index()) {
                result.push(gltf::buffer::Data(Vec::new()));
                continue;
            }
            let bytes = match buffer.source() {
                gltf::buffer::Source::Bin => {
                    let blob = parsed
                        .blob
                        .as_deref()
                        .ok_or_else(|| XorError::message("GLB缺实际BIN块"))?;
                    self.charge(blob.len() as u64)?;
                    fallible_copy(blob)?
                }
                gltf::buffer::Source::Uri(value) => self.uri(value, Some("buffer"))?.0,
            };
            if bytes.len() < buffer.length() {
                return Err(XorError::message("模型buffer比声明长度短"));
            }
            result.push(gltf::buffer::Data(bytes));
            self.retain(result.last().expect("刚加入实际buffer").0.len() as u64)?;
        }
        Ok(result)
    }
    pub fn uri(&mut self, value: &str, kind: Option<&str>) -> XorResult<(Vec<u8>, Option<String>)> {
        if value.starts_with("data:") {
            let (bytes, mime) = uri::data(value, self.remaining())?;
            if kind == Some("buffer")
                && !matches!(
                    mime.as_str(),
                    "application/octet-stream" | "application/gltf-buffer"
                )
            {
                return Err(XorError::message("模型data buffer MIME不受支持"));
            }
            self.charge(bytes.len() as u64)?;
            return Ok((bytes, Some(mime)));
        }
        let relative = uri::relative(value)?;
        let (root, path) = self
            .origin
            .as_ref()
            .ok_or_else(|| XorError::message("内存模型无外部目录"))?;
        let parent = path
            .parent()
            .ok_or_else(|| XorError::message("模型没有来源目录"))?;
        let path = checked_path(root, &parent.join(relative))?;
        if !self.external.contains_key(&path) {
            let bytes = read(&path, self.remaining())?;
            self.charge(bytes.len() as u64)?;
            self.external.insert(path.clone(), bytes);
        }
        let source = &self.external[&path];
        // 捕获原件和消费者临时copy均记全活working；source预算按唯一捕获计费。
        if self
            .bytes
            .checked_add(source.len() as u64)
            .and_then(|n| n.checked_add(self.extra_live))
            .ok_or_else(budget_error)?
            > self.limits.max_working_bytes
        {
            return Err(budget_error());
        }
        Ok((fallible_copy(source)?, None))
    }
    pub fn proof(&self) -> XorResult<ImportedSourceProof> {
        let (root, path) = self
            .origin
            .as_ref()
            .ok_or_else(|| XorError::message("内存模型无文件来源证明"))?;
        let main = ImportedSourceDependency::from_bytes(root, path, &self.main)?;
        let external = self
            .external
            .iter()
            .map(|(path, bytes)| ImportedSourceDependency::from_bytes(root, path, bytes))
            .collect::<XorResult<Vec<_>>>()?;
        Ok(ImportedSourceProof { main, external })
    }
}
pub(super) fn fallible_copy(source: &[u8]) -> XorResult<Vec<u8>> {
    let mut output = Vec::new();
    output.try_reserve_exact(source.len()).map_err(io_error)?;
    output.extend_from_slice(source);
    Ok(output)
}
pub(super) fn io_error(error: impl std::fmt::Display) -> XorError {
    XorError::message(format!("模型来源/载荷失败: {error}"))
}
pub(super) fn budget_error() -> XorError {
    XorError::message("模型联合来源/工作容量超过限额或溢出")
}
