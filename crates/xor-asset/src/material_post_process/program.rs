//! 真实Material Cook成功后构造，不重新读源、不把历史证明称为当前文件有效。
use super::PostProcessMaterialArtifact;
use crate::AssetImporter;
use crate::{
    shader_module_asset::{self as module, wire},
    AssetId, AssetVersion, ImportedSourceProof,
};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use xor_base::XorResult;

#[derive(Debug)]
pub struct PostProcessMaterialProgram {
    artifact: PostProcessMaterialArtifact,
    module: Arc<module::CookedShaderModule>,
    digest: [u8; 32],
}
impl PartialEq for PostProcessMaterialProgram {
    fn eq(&self, rhs: &Self) -> bool {
        self.artifact == rhs.artifact
            && self.module.report().asset_id() == rhs.module.report().asset_id()
            && self.module.report().version() == rhs.module.report().version()
            && self.module.report().source_proof() == rhs.module.report().source_proof()
    }
}
impl PostProcessMaterialProgram {
    pub(crate) fn from_cook(
        id: AssetId,
        version: AssetVersion,
        proof: ImportedSourceProof,
        artifact: PostProcessMaterialArtifact,
    ) -> XorResult<Self> {
        if !id.is_valid()
            || version.get() == 0
            || proof.external.len() != 1
            || proof.external[0].project_path != artifact.source_path
            || proof.main.bytes > 16 << 20
            || proof.external[0].bytes > wire::MAX_SOURCE_BYTES
            || !std::path::Path::new(&proof.main.project_path)
                .extension()
                .is_some_and(|e| {
                    crate::MaterialImporter::new()
                        .extensions()
                        .iter()
                        .any(|suffix| e.eq_ignore_ascii_case(suffix))
                })
        {
            return Err(wire::fail(
                "ScenePost缺同次XMT身份/成功版本及唯一Module来源证明",
            ));
        }
        crate::import_pipeline::validate_imported_source_shape(
            &proof,
            (16 << 20) + wire::MAX_SOURCE_BYTES,
        )?;
        // 此用途仅持一项外部证明。去掉JSON Vec增长余量，保持Cook和离源Reader
        // 的实际owned目录容量相同，Proof内容及其校验合同保持原样。
        let proof = ImportedSourceProof {
            external: proof.external.into_boxed_slice().into_vec(),
            ..proof
        };
        let checked = artifact.validate()?;
        let encoded = wire::decode(&artifact.module)?;
        let report = module::ModuleCompileReport::from_parts(
            id,
            version,
            proof,
            encoded.target,
            encoded.language,
            checked,
        );
        let module = Arc::new(module::CookedShaderModule::from_material_parts(
            report,
            encoded.source,
            encoded.compiler,
        ));
        let mut h = Sha256::new();
        h.update(b"xor-material-scene-post/1");
        h.update(module.report().digest());
        for entry in [&artifact.vertex_entry, &artifact.fragment_entry] {
            h.update((entry.len() as u32).to_le_bytes());
            h.update(entry.as_bytes());
        }
        // 资源合同变化属于本域的执行身份；不是Core语言的新编译器或IR银行。
        h.update(include_bytes!("contract.rs"));
        h.update(include_bytes!("view.rs"));
        h.update(include_bytes!("view.wgsl"));
        Ok(Self {
            artifact,
            module,
            digest: h.finalize().into(),
        })
    }
    /// 同一CookedModule owned容量加本用途的入口/wire目录，编译IR不驻留。
    pub fn logical_bytes(&self) -> u64 {
        (std::mem::size_of::<Self>() + 2 * std::mem::size_of::<usize>()) as u64
            + self.artifact.source_path.capacity() as u64
            + self.artifact.vertex_entry.capacity() as u64
            + self.artifact.fragment_entry.capacity() as u64
            + self.artifact.module.len() as u64
            + 2 * std::mem::size_of::<usize>() as u64
            + self.module.logical_bytes()
    }
    /// 原Module Importer冷工作策略；不称物理分配/RSS的上界。
    pub fn compile_working_bytes() -> u64 {
        module::source::logical_working_bytes(Default::default())
    }
    pub fn module(&self) -> &module::CookedShaderModule {
        &self.module
    }
    pub fn vertex_entry(&self) -> &str {
        &self.artifact.vertex_entry
    }
    pub fn fragment_entry(&self) -> &str {
        &self.artifact.fragment_entry
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn artifact(&self) -> &PostProcessMaterialArtifact {
        &self.artifact
    }
}
