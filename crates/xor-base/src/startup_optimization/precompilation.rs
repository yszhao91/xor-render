//! 原所有者的precompilation职责；复用同一模型和执行合同。
use super::*;

/// 预编译资源类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceType {
    Shader,
    Texture,
    Mesh,
    Audio,
}

/// 资源预编译器
pub struct ResourcePrecompiler {
    pub(super) compiled: HashMap<ResourceType, Vec<String>>,
    pub(super) cache_hits: usize,
    pub(super) cache_misses: usize,
}

impl ResourcePrecompiler {
    pub fn new() -> Self {
        Self {
            compiled: HashMap::new(),
            cache_hits: 0,
            cache_misses: 0,
        }
    }

    pub fn precompile(&mut self, resource_type: ResourceType, name: String) {
        self.compiled.entry(resource_type).or_default().push(name);
    }

    pub fn is_compiled(&mut self, resource_type: ResourceType, name: &str) -> bool {
        if let Some(resources) = self.compiled.get(&resource_type)
            && resources.contains(&name.to_string())
        {
            self.cache_hits += 1;
            return true;
        }
        self.cache_misses += 1;
        false
    }

    pub fn compiled_count(&self, resource_type: ResourceType) -> usize {
        self.compiled
            .get(&resource_type)
            .map(|v| v.len())
            .unwrap_or(0)
    }

    pub fn total_compiled(&self) -> usize {
        self.compiled.values().map(|v| v.len()).sum()
    }

    pub fn cache_hit_rate(&self) -> f32 {
        let total = self.cache_hits + self.cache_misses;
        if total == 0 {
            0.0
        } else {
            self.cache_hits as f32 / total as f32
        }
    }
}

impl Default for ResourcePrecompiler {
    fn default() -> Self {
        Self::new()
    }
}
