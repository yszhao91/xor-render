//! 资产管线注册与原有版本恢复。
use super::*;

impl ImportPipeline {
    /// 创建新的导入管线
    pub fn new() -> Self {
        Self {
            importers: HashMap::new(),
            version_manager: Arc::new(Mutex::new(AssetVersionManager::new())),
            dependency_graph: Arc::new(Mutex::new(DependencyGraph::new())),
            path_to_asset: Arc::new(Mutex::new(HashMap::new())),
            metadata_store: None,
            artifact_cache: None,
        }
    }

    /// 为项目资产管线启用跨进程导入元数据和版本恢复。
    pub fn with_metadata_root(mut self, root: impl AsRef<Path>) -> XorResult<Self> {
        let store = ImportMetadataStore::open(root.as_ref())?;
        for record in store.records() {
            let path = store.resolve_source_path(&record.source_path);
            self.path_to_asset.lock().insert(path, record.asset_id);
            self.version_manager.lock().restore(
                record.asset_id,
                AssetVersion::new(record.version),
                record.modified_unix_seconds,
                record.content_hash.clone(),
            );
            self.dependency_graph
                .lock()
                .replace_dependencies(record.asset_id, record.dependencies.iter().copied());
        }
        self.artifact_cache = Some(Arc::new(Mutex::new(
            artifact_cache::CookArtifactCache::open(&store.root),
        )));
        self.metadata_store = Some(Arc::new(Mutex::new(store)));
        Ok(self)
    }

    /// 注册导入器
    pub fn register_importer(&mut self, importer: Arc<dyn AssetImporter>) {
        for ext in importer.extensions() {
            self.importers
                .insert(ext.to_ascii_lowercase(), importer.clone());
        }
    }

    /// 根据文件扩展名查找导入器
    pub(super) fn find_importer(&self, path: &Path) -> Option<Arc<dyn AssetImporter>> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        self.importers.get(&ext).cloned()
    }

    /// 判断当前管线是否有匹配的导入器。
    pub fn supports(&self, path: &Path) -> bool {
        self.find_importer(path).is_some()
    }

    /// 只读同一已注册Importer的规范语义与producer身份；不读源、不Cook或另建配置银行。
    pub fn cook_configuration_identity(
        &self,
        path: &Path,
        options: &ImportOptions,
    ) -> XorResult<(ImportOptions, Option<[u8; 32]>)> {
        let importer = self
            .find_importer(path)
            .ok_or_else(|| xor_base::XorError::message("配置身份没有实际注册Importer"))?;
        let options = importer.normalize_options(options)?.into_owned();
        let producer = importer.cook_artifact_fingerprint(&options)?;
        Ok((options, producer))
    }
}
