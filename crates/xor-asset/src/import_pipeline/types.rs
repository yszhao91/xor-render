//! 导入器与实际载荷的公共合同。
use super::*;

/// 同次捕获的源字节身份；路径只允许规范项目相对形式，不保存主机绝对路径。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ImportedSourceDependency {
    pub project_path: String,
    pub bytes: u64,
    pub sha256: [u8; 32],
}

/// 实际导入消耗的主文件与外部文件证明；不承诺文件系统连续快照。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ImportedSourceProof {
    pub main: ImportedSourceDependency,
    pub external: Vec<ImportedSourceDependency>,
}

/// 导入器从同一次捕获解码的载荷和来源；旧导入器默认没有扩展证明。
#[derive(Debug)]
pub struct ImportedSourceOutput {
    pub data: Vec<u8>,
    pub dependencies: Vec<AssetId>,
    pub source_proof: Option<ImportedSourceProof>,
}

/// 导入选项
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ImportOptions {
    /// 是否强制重新导入
    pub force_reimport: bool,
    /// 是否生成缩略图
    pub generate_thumbnail: bool,
    /// 压缩质量（0-100）
    pub compression_quality: Option<u8>,
    /// 自定义元数据
    pub metadata: HashMap<String, String>,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            force_reimport: false,
            generate_thumbnail: true,
            compression_quality: None,
            metadata: HashMap::new(),
        }
    }
}

/// 导入结果
#[derive(Debug)]
pub struct ImportResult {
    /// 资源ID
    pub asset_id: AssetId,
    /// 导入后的版本
    pub version: AssetVersion,
    /// 导入的数据
    pub data: Vec<u8>,
    /// 依赖的资源列表
    pub dependencies: Vec<AssetId>,
    /// 与本次data同源的可移植冷证明；无证明不能恢复要求该合同的新模型。
    pub source_proof: Option<ImportedSourceProof>,
    /// 导入耗时（毫秒）
    pub duration_ms: u64,
}

/// 导入器 trait
///
/// 定义资源导入器的接口，负责将外部文件转换为引擎内部格式
pub trait AssetImporter: Send + Sync {
    /// 支持的文件扩展名
    fn extensions(&self) -> &[&str];

    /// 导入资源
    ///
    /// # 参数
    /// - `path`: 源文件路径
    /// - `options`: 导入选项
    ///
    /// # 返回
    /// 导入后的数据和依赖列表
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)>;

    /// 源IO前规范化真实生效配方；默认导入器保持原选项和修订身份。
    fn normalize_options<'a>(
        &self,
        options: &'a ImportOptions,
    ) -> XorResult<std::borrow::Cow<'a, ImportOptions>> {
        Ok(std::borrow::Cow::Borrowed(options))
    }

    /// Pipeline先规范化一次后消费；默认保持其他导入器原行为。
    /// 实现不得再次把规范化选项回退为另一套隐式配方。
    fn import_normalized(
        &self,
        path: &Path,
        options: &ImportOptions,
    ) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        self.import(path, options)
    }

    /// 从同次捕获消耗的字节产生载荷与证明；Pipeline已规范化options。
    /// 默认保持其他导入器原行为，project_root不参与其旧修订身份。
    fn import_with_source_proof(
        &self,
        path: &Path,
        options: &ImportOptions,
        _project_root: Option<&Path>,
    ) -> XorResult<ImportedSourceOutput> {
        let (data, dependencies) = self.import_normalized(path, options)?;
        Ok(ImportedSourceOutput {
            data,
            dependencies,
            source_proof: None,
        })
    }

    /// 缓存目录仍驻留时的同一实际导入。内置工厂把额外费用并入原joint门。
    /// 未知插件沿原行为；其内部工作峰值不在本批保证内，不能因cache存在拒绝合法插件。
    fn import_with_cook_retained(
        &self,
        path: &Path,
        options: &ImportOptions,
        project_root: Option<&Path>,
        retained_cache_bytes: u64,
    ) -> XorResult<ImportedSourceOutput> {
        if retained_cache_bytes > 0 && self.cook_artifact_fingerprint(options)?.is_some() {
            return Err(xor_base::XorError::message(
                "可缓存插件未实现联合retained额度合同",
            ));
        }
        self.import_with_source_proof(path, options, project_root)
    }

    /// 同次源捕获派生纹理用途；默认拒绝，不回退到反复读取源的旧接口。
    fn import_texture_roles(
        &self,
        _path: &Path,
        _options: &ImportOptions,
        _project_root: &Path,
        _request: &super::TextureRoleImportRequest,
    ) -> XorResult<super::ImportedTextureRoleOutput> {
        Err(xor_base::XorError::message(
            "实际导入器不支持同源纹理用途Cook",
        ))
    }

    /// 需要同次源证明的导入器必须显式声明；不按扩展名或配方字符串猜测。
    fn requires_source_proof(&self) -> bool {
        false
    }

    /// 可重复的实际producer身份；默认未知，不缓存自定义导入器。
    /// 身份须覆盖算法/固定依赖及实际原生编码配方，不等于wire版本或profile。
    /// 可缓存的普通输出若携proof须声明requires_source_proof，命中不能改变证明flavor。
    fn cook_artifact_fingerprint(&self, _options: &ImportOptions) -> XorResult<Option<[u8; 32]>> {
        Ok(None)
    }
    /// 读取缓存wire前的原CPU联合额度；未知能力默认零，不能扩大原冷操作限额。
    fn cook_artifact_read_limits(&self) -> super::CookArtifactReadLimits {
        super::CookArtifactReadLimits::default()
    }
    /// 有界借用验证实际wire和依赖，不能先创建大型typed像素/几何副本。
    fn validate_cook_artifact(&self, _bytes: &[u8], _dependencies: &[AssetId]) -> XorResult<()> {
        Err(xor_base::XorError::message("实际导入器未提供产物借用验证"))
    }

    /// 项目级身份覆盖属于导入上下文；默认沿原无上下文验证，不改变旧自定义Importer。
    fn validate_cook_artifact_in_project(
        &self,
        bytes: &[u8],
        dependencies: &[AssetId],
        _root: &Path,
        _proof: &ImportedSourceProof,
    ) -> XorResult<()> {
        self.validate_cook_artifact(bytes, dependencies)
    }

    /// 检查是否需要重新导入
    ///
    /// 默认实现：总是返回 true
    fn needs_reimport(&self, _path: &Path, _current_version: AssetVersion) -> bool {
        true
    }
}
