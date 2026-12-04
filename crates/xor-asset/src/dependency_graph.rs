// 中文注释：资源依赖图系统

use crate::asset_id::AssetId;
use rcmg_core::DirectedGraph;
use std::collections::{HashMap, HashSet, VecDeque};

/// 可跨线程、可稳定比较的只读依赖边。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AssetDependencyEdge {
    pub asset: AssetId,
    pub dependency: AssetId,
}

/// 资源依赖图
///
/// 用于管理资源之间的依赖关系，支持：
/// - 添加和移除依赖关系
/// - 拓扑排序（确定加载顺序）
/// - 循环依赖检测
/// - 查询依赖和被依赖关系
pub struct DependencyGraph {
    /// 依赖关系：资源 -> 它依赖的资源列表
    dependencies: HashMap<AssetId, HashSet<AssetId>>,
    /// 反向依赖：资源 -> 依赖它的资源列表
    dependents: HashMap<AssetId, HashSet<AssetId>>,
}

impl DependencyGraph {
    /// 创建新的依赖图
    pub fn new() -> Self {
        Self {
            dependencies: HashMap::new(),
            dependents: HashMap::new(),
        }
    }

    /// 添加依赖关系
    ///
    /// # 参数
    /// - `asset`: 资源ID
    /// - `dependency`: 该资源依赖的另一个资源ID
    ///
    /// # 示例
    /// ```
    /// # use xor_asset::{AssetId, DependencyGraph};
    /// let mut graph = DependencyGraph::new();
    /// let material = AssetId::new();
    /// let texture = AssetId::new();
    ///
    /// // 材质依赖纹理
    /// graph.add_dependency(material, texture);
    /// ```
    pub fn add_dependency(&mut self, asset: AssetId, dependency: AssetId) {
        self.dependencies
            .entry(asset)
            .or_default()
            .insert(dependency);

        self.dependents.entry(dependency).or_default().insert(asset);
    }

    /// 原子替换资源的直接依赖，确保重新导入不会保留过期边。
    pub fn replace_dependencies(
        &mut self,
        asset: AssetId,
        dependencies: impl IntoIterator<Item = AssetId>,
    ) {
        let previous = self.dependencies.get(&asset).cloned().unwrap_or_default();
        let next = dependencies.into_iter().collect::<HashSet<_>>();
        for dependency in previous.difference(&next) {
            self.remove_dependency(&asset, dependency);
        }
        for dependency in next {
            self.add_dependency(asset, dependency);
        }
    }

    /// 移除依赖关系
    pub fn remove_dependency(&mut self, asset: &AssetId, dependency: &AssetId) {
        if let Some(deps) = self.dependencies.get_mut(asset) {
            deps.remove(dependency);
            if deps.is_empty() {
                self.dependencies.remove(asset);
            }
        }

        if let Some(deps) = self.dependents.get_mut(dependency) {
            deps.remove(asset);
            if deps.is_empty() {
                self.dependents.remove(dependency);
            }
        }
    }

    /// 移除资源的所有依赖关系
    pub fn remove_asset(&mut self, asset: &AssetId) {
        // 移除该资源的所有依赖
        if let Some(deps) = self.dependencies.remove(asset) {
            for dep in deps {
                if let Some(dependents) = self.dependents.get_mut(&dep) {
                    dependents.remove(asset);
                    if dependents.is_empty() {
                        self.dependents.remove(&dep);
                    }
                }
            }
        }

        // 移除依赖该资源的所有关系
        if let Some(dependents) = self.dependents.remove(asset) {
            for dependent in dependents {
                if let Some(deps) = self.dependencies.get_mut(&dependent) {
                    deps.remove(asset);
                    if deps.is_empty() {
                        self.dependencies.remove(&dependent);
                    }
                }
            }
        }
    }

    /// 获取资源的直接依赖列表
    pub fn get_dependencies(&self, asset: &AssetId) -> Option<&HashSet<AssetId>> {
        self.dependencies.get(asset)
    }

    /// 获取依赖该资源的资源列表
    pub fn get_dependents(&self, asset: &AssetId) -> Option<&HashSet<AssetId>> {
        self.dependents.get(asset)
    }

    /// 获取资源的所有传递依赖（递归）
    pub fn get_all_dependencies(&self, asset: &AssetId) -> HashSet<AssetId> {
        let mut result = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(*asset);

        while let Some(current) = queue.pop_front() {
            if let Some(deps) = self.dependencies.get(&current) {
                for dep in deps {
                    if result.insert(*dep) {
                        queue.push_back(*dep);
                    }
                }
            }
        }

        result
    }

    /// 获取所有传递依赖者，用于资源变更后的完整级联失效。
    pub fn get_all_dependents(&self, asset: &AssetId) -> HashSet<AssetId> {
        let mut result = HashSet::new();
        let mut queue = VecDeque::from([*asset]);
        while let Some(current) = queue.pop_front() {
            if let Some(dependents) = self.dependents.get(&current) {
                for dependent in dependents {
                    if result.insert(*dependent) {
                        queue.push_back(*dependent);
                    }
                }
            }
        }
        result
    }

    /// 生成按 ID 稳定排序的只读快照，供编辑器和诊断层消费。
    pub fn snapshot(&self) -> Vec<AssetDependencyEdge> {
        let mut edges = self
            .dependencies
            .iter()
            .flat_map(|(asset, dependencies)| {
                dependencies.iter().map(|dependency| AssetDependencyEdge {
                    asset: *asset,
                    dependency: *dependency,
                })
            })
            .collect::<Vec<_>>();
        edges.sort_by_key(|edge| (edge.asset.as_u64(), edge.dependency.as_u64()));
        edges
    }

    /// 拓扑排序（返回加载顺序）
    ///
    /// 返回一个资源列表，保证每个资源的依赖都在它之前
    ///
    /// # 错误
    /// 如果存在循环依赖，返回 Err
    /// 就绪节点按稳定资源ID升序，不依赖HashMap迭代顺序。
    pub fn topological_sort(&self) -> Result<Vec<AssetId>, String> {
        // AssetId与u64可逆转换；原正反向索引和资源身份的所有权保持在本服务。
        let mut graph = DirectedGraph::new();
        for asset in self.dependencies.keys().chain(self.dependents.keys()) {
            graph.add_node(asset.as_u64());
        }
        for (asset, deps) in &self.dependencies {
            for dependency in deps {
                graph.add_edge(dependency.as_u64(), asset.as_u64());
            }
        }
        graph
            .try_topological_order()
            .map(|order| order.into_iter().map(AssetId::from_u64).collect())
            .ok_or_else(|| "Circular dependency detected".to_string())
    }

    /// 检测循环依赖
    pub fn has_circular_dependency(&self) -> bool {
        self.topological_sort().is_err()
    }

    /// 检测两个资源之间是否存在循环依赖
    pub fn would_create_cycle(&self, asset: AssetId, dependency: AssetId) -> bool {
        // 如果 dependency 已经（直接或间接）依赖 asset，则会形成循环
        let all_deps = self.get_all_dependencies(&dependency);
        all_deps.contains(&asset)
    }

    /// 清空依赖图
    pub fn clear(&mut self) {
        self.dependencies.clear();
        self.dependents.clear();
    }

    /// 获取依赖图中的资源数量
    pub fn len(&self) -> usize {
        let mut assets: HashSet<AssetId> = HashSet::new();
        assets.extend(self.dependencies.keys().copied());
        assets.extend(self.dependents.keys().copied());
        assets.len()
    }

    /// 检查依赖图是否为空
    pub fn is_empty(&self) -> bool {
        self.dependencies.is_empty() && self.dependents.is_empty()
    }
}

impl Default for DependencyGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod migration_tests;
#[cfg(test)]
mod tests;
