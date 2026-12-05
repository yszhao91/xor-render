/// 构建期Cook流程
///
/// 将原始资源转换为运行时优化格式
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use web_time::{Duration, Instant};

use crate::asset_id::AssetId;
use crate::dependency_graph::DependencyGraph;

#[path = "cook_pipeline/io.rs"]
mod io;

/// Cook管线
pub struct CookPipeline {
    config: CookConfig,
    cache: CookCache,
    tasks: Vec<CookTask>,
    dependency_graph: DependencyGraph,
    cooked_assets: HashSet<AssetId>,
}

impl CookPipeline {
    /// 创建新的Cook管线
    pub fn new(config: CookConfig) -> Self {
        Self {
            config,
            cache: CookCache::new(),
            tasks: Vec::new(),
            dependency_graph: DependencyGraph::new(),
            cooked_assets: HashSet::new(),
        }
    }

    /// 获取配置
    pub fn config(&self) -> &CookConfig {
        &self.config
    }

    /// 扫描资源
    pub fn scan_assets(&mut self) -> Result<usize, String> {
        self.tasks.clear();
        self.dependency_graph.clear();

        let source_dir = self.config.source_dir.clone();
        let output_dir = self.config.output_dir.clone();
        if !source_dir.exists() {
            return Err(format!("Source directory not found: {:?}", source_dir));
        }

        for source_path in io::scan_source_files(&source_dir, &output_dir)? {
            let relative_path = source_path
                .strip_prefix(&source_dir)
                .map(PathBuf::from)
                .map_err(|error| {
                    format!(
                        "资源 {} 不在源目录 {} 内：{error}",
                        source_path.display(),
                        source_dir.display()
                    )
                })?;
            let virtual_path = relative_path.to_string_lossy().replace('\\', "/");
            self.add_task(CookTask::new(
                AssetId::from_virtual_path(&virtual_path),
                source_path,
                output_dir.join(relative_path),
            ));
        }

        Ok(self.tasks.len())
    }

    /// 添加Cook任务
    pub fn add_task(&mut self, task: CookTask) {
        // 添加到依赖图
        for dep in &task.dependencies {
            self.dependency_graph.add_dependency(task.asset_id, *dep);
        }
        self.tasks.push(task);
    }

    /// 构建依赖图
    pub fn build_dependency_graph(&mut self) -> Result<(), String> {
        self.dependency_graph.topological_sort().map(|_| ())
    }

    /// 获取Cook顺序（拓扑排序）
    pub fn get_cook_order(&self) -> Result<Vec<AssetId>, String> {
        // 如果依赖图为空，直接返回所有任务的ID
        let sorted = self.dependency_graph.topological_sort()?;
        if sorted.is_empty() && !self.tasks.is_empty() {
            // 没有依赖关系，按添加顺序返回
            Ok(self.tasks.iter().map(|t| t.asset_id).collect())
        } else {
            Ok(sorted)
        }
    }

    /// 全量Cook
    pub fn cook_all(&mut self) -> Result<Vec<CookResult>, String> {
        self.build_dependency_graph()?;

        let order = self.get_cook_order()?;
        let mut results = Vec::new();

        for asset_id in order {
            if let Some(idx) = self.tasks.iter().position(|t| t.asset_id == asset_id) {
                let start = Instant::now();
                let task = self.tasks[idx].clone();
                match io::calculate_checksum(&task.source_path) {
                    Ok(checksum)
                        if self.cache.is_up_to_date(asset_id, checksum)
                            && task.output_path.is_file() =>
                    {
                        let size = task
                            .output_path
                            .metadata()
                            .map(|metadata| metadata.len())
                            .unwrap_or(0);
                        results.push(CookResult::success(asset_id, size, start.elapsed()));
                    }
                    Ok(checksum) => match io::copy_asset(&task.source_path, &task.output_path) {
                        Ok(output_size) => {
                            self.cache.update(asset_id, checksum);
                            self.cooked_assets.insert(asset_id);
                            results.push(CookResult::success(
                                asset_id,
                                output_size,
                                start.elapsed(),
                            ));
                        }
                        Err(error) => results.push(CookResult::failure(asset_id, error)),
                    },
                    Err(error) => results.push(CookResult::failure(asset_id, error)),
                }
            }
        }

        Ok(results)
    }

    /// 增量Cook（仅Cook变更的资源）
    pub fn cook_incremental(&mut self) -> Result<Vec<CookResult>, String> {
        self.build_dependency_graph()?;

        let mut results = Vec::new();
        let mut dirty_assets = HashSet::new();

        // 检测变更的资源
        for task in &self.tasks {
            match io::calculate_checksum(&task.source_path) {
                Ok(checksum)
                    if self.cache.is_up_to_date(task.asset_id, checksum)
                        && task.output_path.is_file() => {}
                _ => {
                    dirty_assets.insert(task.asset_id);
                }
            }
        }

        // 获取受影响的资源（包括依赖者）
        let mut affected = dirty_assets.clone();
        for asset_id in &dirty_assets {
            affected.extend(self.dependency_graph.get_all_dependents(asset_id));
        }

        // Cook受影响的资源
        let order = self.get_cook_order()?;
        for asset_id in order {
            if affected.contains(&asset_id) {
                if let Some(idx) = self.tasks.iter().position(|t| t.asset_id == asset_id) {
                    let start = Instant::now();
                    let task = self.tasks[idx].clone();
                    match io::calculate_checksum(&task.source_path).and_then(|checksum| {
                        io::copy_asset(&task.source_path, &task.output_path)
                            .map(|output_size| (checksum, output_size))
                    }) {
                        Ok((checksum, output_size)) => {
                            self.cache.update(asset_id, checksum);
                            self.cooked_assets.insert(asset_id);
                            results.push(CookResult::success(
                                asset_id,
                                output_size,
                                start.elapsed(),
                            ));
                        }
                        Err(error) => results.push(CookResult::failure(asset_id, error)),
                    }
                }
            }
        }

        Ok(results)
    }

    /// 获取Cook统计
    pub fn get_statistics(&self) -> CookStatistics {
        CookStatistics {
            total_tasks: self.tasks.len(),
            cooked_assets: self.cooked_assets.len(),
            cache_hits: self.cache.checksums.len(),
        }
    }

    /// 清空缓存
    pub fn clear_cache(&mut self) {
        self.cache.checksums.clear();
        self.cooked_assets.clear();
    }
}

#[cfg(test)]
#[path = "cook_pipeline/tests.rs"]
mod tests;

#[path = "cook_pipeline/configuration.rs"]
mod configuration;
pub use configuration::CompressionLevel;
pub use configuration::CookConfig;
pub use configuration::TargetPlatform;
#[path = "cook_pipeline/tasks.rs"]
mod tasks;
use tasks::CookCache;
pub use tasks::CookResult;
pub use tasks::CookStatistics;
pub use tasks::CookTask;
