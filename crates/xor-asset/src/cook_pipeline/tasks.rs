//! 原所有者的tasks职责；复用同一模型和执行合同。
use super::*;

/// Cook任务
#[derive(Debug, Clone)]
pub struct CookTask {
    pub asset_id: AssetId,
    pub source_path: PathBuf,
    pub output_path: PathBuf,
    pub dependencies: Vec<AssetId>,
    pub priority: u32,
}

impl CookTask {
    pub fn new(asset_id: AssetId, source_path: PathBuf, output_path: PathBuf) -> Self {
        Self {
            asset_id,
            source_path,
            output_path,
            dependencies: Vec::new(),
            priority: 0,
        }
    }

    pub fn with_dependencies(mut self, deps: Vec<AssetId>) -> Self {
        self.dependencies = deps;
        self
    }

    pub fn with_priority(mut self, priority: u32) -> Self {
        self.priority = priority;
        self
    }
}

/// Cook结果
#[derive(Debug, Clone)]
pub struct CookResult {
    pub asset_id: AssetId,
    pub success: bool,
    pub output_size: u64,
    pub cook_time: Duration,
    pub error: Option<String>,
}

impl CookResult {
    pub fn success(asset_id: AssetId, output_size: u64, cook_time: Duration) -> Self {
        Self {
            asset_id,
            success: true,
            output_size,
            cook_time,
            error: None,
        }
    }

    pub fn failure(asset_id: AssetId, error: String) -> Self {
        Self {
            asset_id,
            success: false,
            output_size: 0,
            cook_time: Duration::ZERO,
            error: Some(error),
        }
    }
}

/// Cook缓存
#[derive(Debug)]
pub(super) struct CookCache {
    pub(super) checksums: HashMap<AssetId, u64>,
}

impl CookCache {
    pub(super) fn new() -> Self {
        Self {
            checksums: HashMap::new(),
        }
    }

    pub(super) fn is_up_to_date(&self, asset_id: AssetId, checksum: u64) -> bool {
        self.checksums.get(&asset_id) == Some(&checksum)
    }

    pub(super) fn update(&mut self, asset_id: AssetId, checksum: u64) {
        self.checksums.insert(asset_id, checksum);
    }
}

/// Cook统计信息
#[derive(Debug, Clone, Copy)]
pub struct CookStatistics {
    pub total_tasks: usize,
    pub cooked_assets: usize,
    pub cache_hits: usize,
}
