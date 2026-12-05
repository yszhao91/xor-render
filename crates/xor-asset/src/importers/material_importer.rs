//! 唯一XMT材质导入器；.mat等旧后缀共用Reader，不产生第二材质系统。

use std::path::Path;

use xor_base::{XorError, XorResult};

use crate::{AssetId, AssetImporter, ImportOptions};

use super::material_payload::MaterialPayload;
mod cache;
#[cfg(test)]
mod explicit_mip_tests;
#[cfg(test)]
mod named_parameter_tests;
mod relink;
pub use relink::{MaterialProgramReference, MaterialProgramRelinkTarget};
mod source;

#[derive(Debug, Default)]
pub struct MaterialImporter;

impl MaterialImporter {
    pub const fn new() -> Self {
        Self
    }

    /// 对候选作者文本复用原XMT捕获/编译合同，只读取实际程序，不写Cook或发布凭据。
    /// retained是调用者仍持有的源与编译产物字节数，计入原联合读取额度。
    pub fn decode_author_candidate(
        root: &Path,
        source: &str,
        identities: &crate::AssetIdentityStore,
        retained: u64,
    ) -> XorResult<(MaterialPayload, Option<crate::ImportedSourceDependency>)> {
        source::decode(source, root, Some(identities), retained)
    }

    pub fn load_material(&self, path: &Path) -> XorResult<MaterialPayload> {
        source::capture(path, None, None, 0).map(|(payload, _)| payload)
    }
}

impl AssetImporter for MaterialImporter {
    fn extensions(&self) -> &[&str] {
        &["xmt", "xmat", "xor-material", "mat"]
    }
    fn requires_source_proof(&self) -> bool {
        true
    }

    fn cook_artifact_fingerprint(&self, _options: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        let Some(common) = super::cook_artifact_identity::fingerprint(
            b"material-json-12-domain-program-proof-v5",
            &xor_xsl::compiler_fingerprint(),
            Some(xor_xsl::native_wgsl::compiler_fingerprint()),
        ) else {
            return Ok(None);
        };
        h.update(common);
        h.update(xor_xsl::shader_module::compiler_fingerprint());
        for source in [
            include_str!("material_payload/domain.rs"),
            include_str!("material_payload/program.rs"),
            include_str!("material_payload/artifact.rs"),
            include_str!("../material_post_process/contract.rs"),
            include_str!("../material_post_process/artifact.rs"),
            include_str!("../material_post_process/program.rs"),
            include_str!("../material_post_process/publication.rs"),
            include_str!("material_importer/source.rs"),
            include_str!("material_payload.rs"),
            include_str!("../material_post_process/view.rs"),
            include_str!("../material_post_process/view.wgsl"),
            include_str!("../shader_module_asset/source.rs"),
        ] {
            h.update((source.len() as u64).to_le_bytes());
            h.update(source.as_bytes());
        }
        Ok(Some(h.finalize().into()))
    }
    fn cook_artifact_read_limits(&self) -> crate::CookArtifactReadLimits {
        crate::CookArtifactReadLimits {
            max_wire_bytes: 16 << 20,
            max_joint_bytes: 1 << 30,
            retained_source_bytes: source::MAX_SOURCE_BYTES,
            decode_multiplier: 16,
            fixed_working_bytes: source::MAX_SOURCE_BYTES * source::SOURCE_PARSE_FACTOR
                + 65_536
                + crate::PostProcessMaterialProgram::compile_working_bytes(),
        }
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        cache::validate(bytes, dependencies, None)
    }
    fn validate_cook_artifact_in_project(
        &self,
        bytes: &[u8],
        dependencies: &[AssetId],
        root: &Path,
        proof: &crate::ImportedSourceProof,
    ) -> XorResult<()> {
        cache::validate(bytes, dependencies, Some((root, proof)))
    }
    fn import_with_cook_retained(
        &self,
        path: &Path,
        _options: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<crate::ImportedSourceOutput> {
        produce(path, root, retained)
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let output = self.import_with_source_proof(path, options, None)?;
        Ok((output.data, output.dependencies))
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        _options: &ImportOptions,
        root: Option<&Path>,
    ) -> XorResult<crate::ImportedSourceOutput> {
        produce(path, root, 0)
    }
}
fn produce(
    path: &Path,
    root: Option<&Path>,
    retained: u64,
) -> XorResult<crate::ImportedSourceOutput> {
    let ids = root.map(crate::AssetIdentityStore::open).transpose()?;
    let (material, proof) = source::capture(path, root, ids.as_ref(), retained)?;
    let dependencies = dependency_ids(&material, ids.as_ref());
    let data = serde_json::to_vec(&material)
        .map_err(|e| XorError::message(format!("编码材质载荷失败：{e}")))?;
    Ok(crate::ImportedSourceOutput {
        data,
        dependencies,
        source_proof: Some(proof),
    })
}

// 冷导入与缓存命中共用原稳定身份Owner；没有项目上下文时保留旧路径ID合同。
fn dependency_ids(
    payload: &MaterialPayload,
    identities: Option<&crate::AssetIdentityStore>,
) -> Vec<AssetId> {
    payload
        .parent
        .iter()
        .map(String::as_str)
        .chain(payload.textures.dependencies())
        .map(|uri| {
            identities.map_or_else(
                || AssetId::from_virtual_path(uri),
                |store| store.id_for(uri),
            )
        })
        .collect()
}
#[cfg(test)]
mod program_tests;
#[cfg(test)]
mod typed_xsl_tests;
#[cfg(test)]
mod unified_tests;
#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    const VALID: &str = r#"
schema = "xor-material/12"
name = "Polished Copper"

[parameters]
base_color = [0.95, 0.64, 0.54, 1.0]
metallic = 1.0
roughness = 0.18

[textures]
base_color = "textures/copper_base.png"
normal = "textures/copper_normal.png"
"#;

    #[test]
    fn material_round_trips_and_reports_dependencies() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("copper.mat");
        fs::write(&path, VALID).unwrap();

        let (bytes, dependencies) = MaterialImporter::new()
            .import(&path, &ImportOptions::default())
            .unwrap();
        let payload: MaterialPayload = serde_json::from_slice(&bytes).unwrap();

        assert_eq!(payload.name, "Polished Copper");
        assert_eq!(payload.parameters.metallic, Some(1.0));
        assert_eq!(dependencies.len(), 2);
        assert_eq!(
            dependencies[0],
            AssetId::from_virtual_path("textures/copper_base.png")
        );
    }

    #[test]
    fn instance_parent_is_a_dependency() {
        let payload = MaterialPayload::from_toml_str(
            r#"
schema = "xor-material/12"
name = "Red Paint"
parent = "materials/paint_base.mat"
[parameters]
base_color = [0.8, 0.02, 0.01, 1.0]
"#,
        )
        .unwrap();
        assert_eq!(payload.parent.as_deref(), Some("materials/paint_base.mat"));
    }

    #[test]
    fn invalid_ranges_and_schema_are_rejected() {
        assert!(MaterialPayload::from_toml_str(
            r#"
schema = "xor-material/99"
name = "Broken"
"#
        )
        .is_err());
        assert!(MaterialPayload::from_toml_str(
            r#"
schema = "xor-material/12"
name = "Broken"
[parameters]
roughness = -1.0
"#
        )
        .is_err());
    }
}

#[cfg(test)]
mod author_mask_tests;
