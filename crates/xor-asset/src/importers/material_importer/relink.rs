//! 单件应用与批量预览共享原生XMT、Shader身份和源路径准入。
use super::*;
use crate::{AssetIdentityStore, ImportedSourceDependency, MaterialDomain};
use serde::Serialize;
use serde_json::Value;

/// 复用一次项目身份表，检查保存的原生XMT是否引用同一个已移动的Shader。
pub struct MaterialProgramRelinkTarget<'a> {
    root: &'a Path,
    source: &'a str,
    destination: &'a str,
    identities: AssetIdentityStore,
    shader_id: AssetId,
}

/// 当前磁盘作者的身份、修订与用途；单件应用仍须重新读取。
#[derive(Debug, Serialize)]
pub struct MaterialProgramReference {
    pub document_id: String,
    pub revision: u64,
    pub domain: MaterialDomain,
}

impl<'a> MaterialProgramRelinkTarget<'a> {
    /// 确认原源路径已移走，并沿原项目身份表解析目标。
    pub fn open(root: &'a Path, source: &'a str, destination: &'a str) -> XorResult<Self> {
        for path in [source, destination] {
            ImportedSourceDependency::validate_project_path(path)?;
            if path
                .split('/')
                .next()
                .is_some_and(|part| part.eq_ignore_ascii_case(".xor"))
            {
                return Err(XorError::message("Shader作者不能使用项目内部服务目录"));
            }
        }
        let extension = |path: &Path| {
            path.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
        };
        let source_extension = extension(Path::new(source));
        if source == destination
            || !matches!(source_extension.as_deref(), Some("xsl" | "wgsl"))
            || source_extension != extension(Path::new(destination))
        {
            return Err(XorError::message(
                "重新关联须使用不同路径和相同的Shader后缀",
            ));
        }
        match std::fs::symlink_metadata(root.join(source)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(XorError::message(format!("检查旧Shader路径失败：{error}"))),
            Ok(_) => check_case_rename(root, source, destination)?,
        }
        let identities = AssetIdentityStore::open(root)?;
        let shader_id = identities.id_for(destination);
        identities.verify_reference_path(shader_id, destination)?;
        Ok(Self {
            root,
            source,
            destination,
            identities,
            shader_id,
        })
    }

    /// 预览只核目标的实际路径、UTF-8与读取上限。单件应用负责完整程序验证。
    pub fn verify_preview_source(&self) -> XorResult<AssetId> {
        let (_, proof) = ImportedSourceDependency::capture_utf8(
            self.root,
            &self.root.join(self.destination),
            xor_xsl::MAX_SOURCE_BYTES as u64,
        )?;
        self.accept_proof(&proof)?;
        Ok(self.shader_id)
    }

    /// 仅返回用原程序且保存同一稳定Shader身份的原生作者。
    pub fn inspect(&self, original: &str) -> XorResult<Option<MaterialProgramReference>> {
        let (document, old) = author_document(original)?;
        if old.program.as_ref().map(|program| program.path()) != Some(self.source) {
            return Ok(None);
        }
        self.dependency_index(&document)?;
        Ok(Some(MaterialProgramReference {
            document_id: document["document_id"]
                .as_str()
                .ok_or_else(|| XorError::message("XMT文档身份缺失"))?
                .into(),
            revision: revision(&document)?,
            domain: old.domain,
        }))
    }

    fn dependency_index(&self, document: &Value) -> XorResult<usize> {
        let expected_id = format!("asset:{:016x}", self.shader_id.as_u64());
        let (index, dependency) = document["dependencies"]
            .as_array()
            .ok_or_else(|| XorError::message("XMT没有依赖数组"))?
            .iter()
            .enumerate()
            .find(|(_, dep)| dep["uri"] == self.source && dep["document_type"] == "xor.shader")
            .ok_or_else(|| XorError::message("XMT缺少原Shader依赖声明"))?;
        if dependency["document_id"] != expected_id {
            return Err(XorError::message("目标Shader与已声明的原稳定资产身份不同"));
        }
        Ok(index)
    }

    fn accept_proof(&self, proof: &ImportedSourceDependency) -> XorResult<()> {
        if proof.project_path != self.destination {
            return Err(XorError::message("目标Shader必须使用项目规范作者路径"));
        }
        Ok(())
    }
}

fn check_case_rename(root: &Path, source: &str, destination: &str) -> XorResult<()> {
    if cfg!(windows)
        && Path::new(source).parent() == Path::new(destination).parent()
        && source.eq_ignore_ascii_case(destination)
        && ImportedSourceDependency::actual_project_path(root, &root.join(source))? == destination
        && ImportedSourceDependency::actual_project_path(root, &root.join(destination))?
            == destination
    {
        return Ok(());
    }
    Err(XorError::message(
        "原Shader路径仍有文件；请先使用原资产移动操作",
    ))
}

fn author_document(original: &str) -> XorResult<(Value, MaterialPayload)> {
    let document = xor_document::validate_source(xor_document::NativeKind::Material, original)
        .map_err(XorError::message)?;
    Ok((document, MaterialPayload::from_source_str(original)?))
}

fn revision(document: &Value) -> XorResult<u64> {
    document["revision"]
        .as_u64()
        .ok_or_else(|| XorError::message("XMT文档修订缺失"))
}

impl MaterialImporter {
    /// 为已移动的同一Shader准备完整正文，并由原导入器检查实际程序。
    pub fn prepare_program_relink(
        root: &Path,
        original: &str,
        source: &str,
        destination: &str,
        expected_revision: u64,
    ) -> XorResult<String> {
        let (mut document, old) = author_document(original)?;
        if revision(&document)? != expected_revision {
            return Err(XorError::message("XMT修订已变更，请重新读取"));
        }
        if old.program.as_ref().map(|program| program.path()) != Some(source) {
            return Err(XorError::message("XMT没有引用指定的原着色源"));
        }
        let target = MaterialProgramRelinkTarget::open(root, source, destination)?;
        let index = target.dependency_index(&document)?;
        document["dependencies"][index]["uri"] = destination.into();
        document["payload"]["program"]["path"] = destination.into();
        let next = serde_json::to_string_pretty(&document)
            .map_err(|error| XorError::message(error.to_string()))?
            + "\n";
        let (_, proof) = source::decode(&next, root, Some(&target.identities), 0)?;
        target.accept_proof(&proof.ok_or_else(|| XorError::message("XMT未产生程序外源证明"))?)?;
        Ok(next)
    }
}
