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
    root: PathBuf,
    path: PathBuf,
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
            root,
            path,
            main,
            external: BTreeMap::new(),
            bytes,
            extra_live: 0,
            limits,
        })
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
        let parent = self
            .path
            .parent()
            .ok_or_else(|| XorError::message("模型没有来源目录"))?;
        let path = checked_path(&self.root, &parent.join(relative))?;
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
        let main = ImportedSourceDependency::from_bytes(&self.root, &self.path, &self.main)?;
        let external = self
            .external
            .iter()
            .map(|(path, bytes)| ImportedSourceDependency::from_bytes(&self.root, path, bytes))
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
