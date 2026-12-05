/// 中文说明：级联加载策略优化
///
/// 实现资源级联加载的两种策略：
/// - 深度优先：递归加载依赖链，优先完成单个资源的完整依赖
/// - 广度优先：按层级加载资源，优先加载所有直接依赖
use crate::asset_id::AssetId;
use crate::dependency_graph::DependencyGraph;
use std::collections::{HashMap, HashSet, VecDeque};

/// 加载策略
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadStrategy {
    /// 深度优先：先加载依赖链
    DepthFirst,
    /// 广度优先：先加载同级资源
    BreadthFirst,
}

/// 资源优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

/// 级联加载器
pub struct CascadeLoader {
    dependency_graph: DependencyGraph,
    strategy: LoadStrategy,
    priorities: HashMap<AssetId, LoadPriority>,
    loaded: HashSet<AssetId>,
}

impl CascadeLoader {
    /// 创建新的级联加载器
    pub fn new(strategy: LoadStrategy) -> Self {
        Self {
            dependency_graph: DependencyGraph::new(),
            strategy,
            priorities: HashMap::new(),
            loaded: HashSet::new(),
        }
    }

    /// 添加资源依赖
    pub fn add_dependency(&mut self, from: AssetId, to: AssetId) -> Result<(), String> {
        self.dependency_graph.add_dependency(from, to);
        Ok(())
    }

    /// 设置资源优先级
    pub fn set_priority(&mut self, resource: AssetId, priority: LoadPriority) {
        self.priorities.insert(resource, priority);
    }

    /// 获取资源优先级
    pub fn get_priority(&self, resource: &AssetId) -> LoadPriority {
        self.priorities
            .get(resource)
            .copied()
            .unwrap_or(LoadPriority::Normal)
    }

    /// 切换加载策略
    pub fn set_strategy(&mut self, strategy: LoadStrategy) {
        self.strategy = strategy;
    }

    /// 获取当前策略
    pub fn strategy(&self) -> LoadStrategy {
        self.strategy
    }

    /// 标记资源已加载
    pub fn mark_loaded(&mut self, resource: AssetId) {
        self.loaded.insert(resource);
    }

    /// 检查资源是否已加载
    pub fn is_loaded(&self, resource: &AssetId) -> bool {
        self.loaded.contains(resource)
    }

    /// 计算加载顺序
    pub fn compute_load_order(&self, root: &AssetId) -> Result<Vec<AssetId>, String> {
        match self.strategy {
            LoadStrategy::DepthFirst => self.depth_first_order(root),
            LoadStrategy::BreadthFirst => self.breadth_first_order(root),
        }
    }

    /// 深度优先加载顺序（后序遍历：先加载依赖，再加载资源本身）
    fn depth_first_order(&self, root: &AssetId) -> Result<Vec<AssetId>, String> {
        let mut order = Vec::new();
        let mut visited = HashSet::new();
        self.dfs_visit(root, &mut visited, &mut order);
        Ok(order)
    }

    /// DFS递归访问
    fn dfs_visit(&self, node: &AssetId, visited: &mut HashSet<AssetId>, order: &mut Vec<AssetId>) {
        if visited.contains(node) {
            return;
        }
        visited.insert(*node);

        // 先递归访问所有依赖（按优先级排序）
        if let Some(deps) = self.dependency_graph.get_dependencies(node) {
            let mut deps_vec: Vec<AssetId> = deps.iter().copied().collect();
            deps_vec.sort_by_key(|asset| std::cmp::Reverse(self.get_priority(asset)));

            for dep in deps_vec {
                self.dfs_visit(&dep, visited, order);
            }
        }

        // 最后添加当前节点（后序遍历）
        order.push(*node);
    }

    /// 广度优先加载顺序
    fn breadth_first_order(&self, root: &AssetId) -> Result<Vec<AssetId>, String> {
        let mut order = Vec::new();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(*root);

        while let Some(resource) = queue.pop_front() {
            if visited.contains(&resource) {
                continue;
            }

            visited.insert(resource);
            order.push(resource);

            // 获取依赖并按优先级排序
            if let Some(deps) = self.dependency_graph.get_dependencies(&resource) {
                let mut deps_vec: Vec<AssetId> = deps.iter().copied().collect();
                deps_vec.sort_by_key(|asset| std::cmp::Reverse(self.get_priority(asset)));

                // 将依赖加入队列
                for dep in deps_vec {
                    if !visited.contains(&dep) {
                        queue.push_back(dep);
                    }
                }
            }
        }

        Ok(order)
    }

    /// 计算加载进度
    pub fn compute_progress(&self, root: &AssetId) -> Result<(usize, usize), String> {
        let all_deps = self.dependency_graph.get_all_dependencies(root);
        let total = all_deps.len() + 1; // +1 for root
        let loaded = all_deps.iter().filter(|d| self.is_loaded(d)).count()
            + if self.is_loaded(root) { 1 } else { 0 };
        Ok((loaded, total))
    }
}

#[cfg(test)]
mod tests;
