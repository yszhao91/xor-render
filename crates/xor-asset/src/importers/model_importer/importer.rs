//! 原AssetImporter冷事务桥；同捕获载荷和证明一起返回。
use super::*;
impl AssetImporter for ModelImporter {
    fn extensions(&self) -> &[&str] {
        &["gltf", "glb"]
    }
    fn requires_source_proof(&self) -> bool {
        true
    }
    fn normalize_options<'a>(
        &self,
        options: &'a ImportOptions,
    ) -> XorResult<std::borrow::Cow<'a, ImportOptions>> {
        settings::normalize(&self.default_settings, options)
    }
    fn cook_artifact_fingerprint(&self, options: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        artifact::identity(self, options)
    }
    fn cook_artifact_read_limits(&self) -> crate::CookArtifactReadLimits {
        artifact::limits(self)
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        super::super::cook_artifact_identity::no_dependencies(dependencies)?;
        validate_encoded_model_payload(bytes, self.limits)
    }
    fn import_with_cook_retained(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<crate::ImportedSourceOutput> {
        if retained == 0 {
            return self.import_with_source_proof(path, options, root);
        }
        let mut limits = self.limits;
        limits.max_working_bytes = limits
            .max_working_bytes
            .checked_sub(retained)
            .ok_or_else(|| XorError::message("缓存目录超出Model联合working额度"))?;
        let bounded = Self {
            default_settings: self.default_settings.clone(),
            limits,
            textures: self.textures.clone(),
        };
        bounded.import_with_source_proof(path, options, root)
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let options = self.normalize_options(options)?;
        self.import_normalized(path, options.as_ref())
    }
    fn import_normalized(
        &self,
        path: &Path,
        options: &ImportOptions,
    ) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let output = self.import_with_source_proof(path, options, None)?;
        Ok((output.data, output.dependencies))
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        options: &ImportOptions,
        project_root: Option<&Path>,
    ) -> XorResult<crate::import_pipeline::ImportedSourceOutput> {
        let settings = settings::parse(&self.default_settings, options)?;
        let (model, proof) = self.load_captured(path, &settings, project_root)?;
        Ok(crate::import_pipeline::ImportedSourceOutput {
            data: encode_model_payload(&model, self.limits)?,
            dependencies: Vec::new(),
            source_proof: Some(proof),
        })
    }
}
