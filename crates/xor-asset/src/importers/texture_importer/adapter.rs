//! 对象安全实际Importer入口；普通导入兼容，角色路径同一次捕获。
use super::*;
use crate::{AssetId, AssetImporter};
impl AssetImporter for TextureImporter {
    fn extensions(&self) -> &[&str] {
        &["png", "jpg", "jpeg", "bmp", "tga", "dds"]
    }

    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let normalized = self.normalize_options(options)?;
        self.import_normalized(path, normalized.as_ref())
    }

    // 同一次canonical选项进入import_normalized；非Legacy默认factory显式legacy保留override键。
    // 默认Legacy factory的缺键保持Borrowed，显式legacy移键，不改变历史receipt。
    fn normalize_options<'a>(
        &self,
        options: &'a ImportOptions,
    ) -> XorResult<std::borrow::Cow<'a, ImportOptions>> {
        self.normalize_texture_options(options)
    }

    fn import_with_cook_retained(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<crate::ImportedSourceOutput> {
        if retained != 0 {
            self.preflight_artifact_primary(path, options, retained)?;
        }
        self.import_with_source_proof(path, options, root)
    }
    fn import_texture_roles(
        &self,
        path: &Path,
        options: &ImportOptions,
        project_root: &Path,
        request: &crate::TextureRoleImportRequest,
    ) -> XorResult<crate::ImportedTextureRoleOutput> {
        self.import_roles(path, options, project_root, request)
    }

    fn cook_artifact_fingerprint(&self, options: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        self.artifact_identity(options)
    }
    fn cook_artifact_read_limits(&self) -> crate::CookArtifactReadLimits {
        self.artifact_limits()
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        super::super::cook_artifact_identity::no_dependencies(dependencies)?;
        TexturePayload::validate_encoded(bytes)
    }

    fn import_normalized(
        &self,
        path: &Path,
        options: &ImportOptions,
    ) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let payload = self.load_payload(path, &self.get_settings(options, false)?)?;
        Ok((payload.encode()?, Vec::new()))
    }
}
