//! 显式请求的临时Importer；不注册到普通Shader扫描，不保留IR银行。
mod identity;
mod library;
mod source;
use crate::shader_module_asset::{
    wire, CheckedModule, CookedShaderModule, ModuleCompileRequest, ModuleLibraryLinkRecipe,
    ShaderModuleLanguage,
};
use crate::{
    AssetId, AssetImporter, ImportOptions, ImportResult, ImportedSourceOutput, ImportedSourceProof,
};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use xor_base::XorResult;

pub(crate) struct ShaderModuleImporter {
    request: ModuleCompileRequest,
    language: ShaderModuleLanguage,
    library: Option<LibraryInputs>,
    // 只在本次同步Cook中交接已证明的报告；没有Naga IR、跨请求缓存或Ready状态。
    checked: Mutex<Option<CheckedModule>>,
}
struct LibraryInputs {
    recipe: ModuleLibraryLinkRecipe,
    sources: Vec<(AssetId, PathBuf)>,
    canonical: String,
}
impl ShaderModuleImporter {
    pub(crate) fn new(request: ModuleCompileRequest, path: &Path) -> XorResult<Self> {
        Ok(Self {
            request,
            language: ShaderModuleLanguage::from_path(path)?,
            library: None,
            checked: Mutex::new(None),
        })
    }
    pub(crate) fn linked(
        request: ModuleCompileRequest,
        path: &Path,
        mut recipe: ModuleLibraryLinkRecipe,
        mut sources: Vec<(AssetId, PathBuf)>,
    ) -> XorResult<Self> {
        let mut importer = Self::new(request, path)?;
        recipe.normalize(request.asset_id, request.target)?;
        sources.sort_by_key(|(id, _)| id.as_u64());
        if importer.language != ShaderModuleLanguage::Wgsl
            || sources.len() != recipe.libraries.len()
            || sources
                .iter()
                .zip(&recipe.libraries)
                .any(|((id, path), group)| {
                    *id != group.library_asset_id
                        || !matches!(
                            ShaderModuleLanguage::from_path(path),
                            Ok(ShaderModuleLanguage::Wgsl)
                        )
                })
        {
            return Err(wire::fail("链接Module和Library必须为原生WGSL来源"));
        }
        let canonical = recipe.cook_options()?;
        importer.library = Some(LibraryInputs {
            recipe,
            sources,
            canonical,
        });
        Ok(importer)
    }
    fn dependency_ids(&self) -> Vec<AssetId> {
        self.library.as_ref().map_or_else(Vec::new, |input| {
            input.sources.iter().map(|(id, _)| *id).collect()
        })
    }
    fn working_bytes(&self) -> u64 {
        let base = crate::shader_module_asset::source::logical_working_bytes(self.request.limits);
        // 链接时同时持库、消费模块、派生IR和写出验证工作形状。
        if self.library.is_some() {
            base.saturating_mul(4)
        } else {
            base
        }
    }
    pub(crate) fn options(&self) -> ImportOptions {
        let mut options = ImportOptions {
            generate_thumbnail: false,
            ..Default::default()
        };
        for (key, value) in [
            ("xor.shader.purpose", "module".into()),
            ("xor.shader.language", self.language.as_str().into()),
            (
                "xor.shader.naga_version",
                xor_xsl::shader_module::NAGA_VERSION.into(),
            ),
            (
                "xor.shader.target_bits",
                self.request.target.naga29_bits().to_string(),
            ),
        ] {
            options.metadata.insert(key.into(), value);
        }
        if let Some(input) = &self.library {
            options
                .metadata
                .insert("xor.shader.library_link".into(), input.canonical.clone());
        }
        options
    }
    pub(crate) fn cooked(&self, imported: ImportResult) -> CookedShaderModule {
        let checked = self
            .checked
            .lock()
            .take()
            .expect("成功Module Cook必已通过同次编译");
        CookedShaderModule::from_checked(imported, self.request.target, self.language, checked)
    }
}
impl AssetImporter for ShaderModuleImporter {
    fn extensions(&self) -> &[&str] {
        &["xsl", "wgsl"]
    }
    fn requires_source_proof(&self) -> bool {
        true
    }
    fn normalize_options<'a>(
        &self,
        options: &'a ImportOptions,
    ) -> XorResult<std::borrow::Cow<'a, ImportOptions>> {
        if options != &self.options() {
            return Err(wire::fail("用途/语言/目标配方不同"));
        }
        Ok(std::borrow::Cow::Borrowed(options))
    }
    fn cook_artifact_fingerprint(&self, _options: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        Ok(identity::fingerprint())
    }
    fn cook_artifact_read_limits(&self) -> crate::CookArtifactReadLimits {
        crate::CookArtifactReadLimits {
            max_wire_bytes: wire::MAX_WIRE_BYTES,
            max_joint_bytes: 1 << 30,
            retained_source_bytes: wire::MAX_SOURCE_BYTES,
            decode_multiplier: 4,
            fixed_working_bytes: self.working_bytes(),
        }
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let output = self.import_with_source_proof(path, options, None)?;
        Ok((output.data, output.dependencies))
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
    ) -> XorResult<ImportedSourceOutput> {
        self.import_with_cook_retained(path, options, root, 0)
    }
    fn import_with_cook_retained(
        &self,
        path: &Path,
        options: &ImportOptions,
        root: Option<&Path>,
        retained: u64,
    ) -> XorResult<ImportedSourceOutput> {
        self.normalize_options(options)?;
        let (data, proof, checked) = source::capture(self, path, root, retained)?;
        *self.checked.lock() = Some(checked);
        Ok(ImportedSourceOutput {
            data,
            dependencies: self.dependency_ids(),
            source_proof: Some(proof),
        })
    }
    fn validate_cook_artifact(&self, bytes: &[u8], dependencies: &[AssetId]) -> XorResult<()> {
        super::cook_artifact_identity::no_dependencies(dependencies)?;
        if self.library.is_some() {
            return Err(wire::fail("链接Module Cook须在项目内复核真实库源"));
        }
        let checked = source::validate(self, bytes, "<cooked-module>")?;
        *self.checked.lock() = Some(checked);
        Ok(())
    }
    fn validate_cook_artifact_in_project(
        &self,
        bytes: &[u8],
        dependencies: &[AssetId],
        root: &Path,
        proof: &ImportedSourceProof,
    ) -> XorResult<()> {
        if self.dependency_ids() != dependencies {
            return Err(wire::fail("缓存Module依赖与实际链接配方不同"));
        }
        source::validate_profile(self, bytes)?;
        let (expected, actual_proof, checked) = source::capture(
            self,
            &root.join(&proof.main.project_path),
            Some(root),
            bytes.len() as u64,
        )?;
        if actual_proof != *proof || expected != bytes {
            return Err(wire::fail("缓存派生与同次真实作者源不一致"));
        }
        *self.checked.lock() = Some(checked);
        Ok(())
    }
}
