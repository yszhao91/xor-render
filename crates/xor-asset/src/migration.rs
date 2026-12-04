/// 资源版本迁移系统
///
/// 支持资源格式升级和向后兼容
use std::collections::HashMap;

/// 版本迁移器trait
pub trait Migrator: Send + Sync {
    /// 执行迁移
    fn migrate(&self, data: &[u8]) -> Result<Vec<u8>, String>;

    /// 源版本
    fn source_version(&self) -> u32;

    /// 目标版本
    fn target_version(&self) -> u32;
}

/// 迁移管理器
pub struct MigrationManager {
    /// 迁移映射：(from_version, to_version) -> Migrator
    migrations: HashMap<(u32, u32), Box<dyn Migrator>>,
    /// 当前版本
    current_version: u32,
}

impl MigrationManager {
    /// 创建迁移管理器
    pub fn new(current_version: u32) -> Self {
        Self {
            migrations: HashMap::new(),
            current_version,
        }
    }

    /// 注册迁移器
    pub fn register_migrator(&mut self, migrator: Box<dyn Migrator>) {
        let key = (migrator.source_version(), migrator.target_version());
        self.migrations.insert(key, migrator);
    }

    /// 获取当前版本
    pub fn current_version(&self) -> u32 {
        self.current_version
    }

    /// 迁移数据到当前版本
    pub fn migrate_to_current(&self, data: &[u8], from_version: u32) -> Result<Vec<u8>, String> {
        if from_version == self.current_version {
            return Ok(data.to_vec());
        }

        if from_version > self.current_version {
            return Err(format!(
                "Cannot migrate from future version {} to {}",
                from_version, self.current_version
            ));
        }

        // 构建迁移路径
        let path = self.build_migration_path(from_version, self.current_version)?;

        // 执行迁移链
        let mut current_data = data.to_vec();
        for (from, to) in path {
            if let Some(migrator) = self.migrations.get(&(from, to)) {
                current_data = migrator.migrate(&current_data)?;
            } else {
                return Err(format!("No migrator found for {} -> {}", from, to));
            }
        }

        Ok(current_data)
    }

    /// 构建迁移路径（BFS找最短路径）
    fn build_migration_path(&self, from: u32, to: u32) -> Result<Vec<(u32, u32)>, String> {
        use std::collections::{HashSet, VecDeque};

        let mut queue = VecDeque::new();
        let mut visited = HashSet::new();
        let mut parent: HashMap<u32, (u32, u32)> = HashMap::new();

        queue.push_back(from);
        visited.insert(from);

        while let Some(current) = queue.pop_front() {
            if current == to {
                // 回溯构建路径
                let mut path = Vec::new();
                let mut node = to;
                while node != from {
                    if let Some(&(prev, _)) = parent.get(&node) {
                        path.push((prev, node));
                        node = prev;
                    } else {
                        break;
                    }
                }
                path.reverse();
                return Ok(path);
            }

            // 查找所有可达的下一版本
            for &(from_ver, to_ver) in self.migrations.keys() {
                if from_ver == current && !visited.contains(&to_ver) {
                    visited.insert(to_ver);
                    parent.insert(to_ver, (current, to_ver));
                    queue.push_back(to_ver);
                }
            }
        }

        Err(format!("No migration path found from {} to {}", from, to))
    }

    /// 检查是否可以迁移
    pub fn can_migrate(&self, from_version: u32, to_version: u32) -> bool {
        if from_version == to_version {
            return true;
        }
        self.build_migration_path(from_version, to_version).is_ok()
    }
}

#[cfg(test)]
mod tests;
