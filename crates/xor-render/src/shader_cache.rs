use crate::shader::{ShaderModule, ShaderSource};
use std::collections::HashMap;

/// 历史CPU源码记录表，只按名称保留`ShaderModule`及创建时间。
///
/// 本类型不校验WGSL、不调用GPU、不持有PSO，也不属于生产材质编译缓存。
/// 材质作者应使用`xor-xsl`/`xor-asset`产物，设备程序由`canvas_wgpu`唯一Owner准备。
#[derive(Debug, Default)]
pub struct ShaderCache {
    /// 缓存的着色器模块（key: 着色器名称）
    modules: HashMap<String, ShaderModule>,
}

impl ShaderCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// 获取或登记源码，返回首次登记时间；历史方法名不表示发生了编译。
    pub fn get_or_compile(&mut self, source: ShaderSource) -> web_time::SystemTime {
        let name = source.name.clone();
        let module = self
            .modules
            .entry(name)
            .or_insert_with(|| ShaderModule::new(source));
        module.compiled_at
    }

    /// 检查着色器是否已缓存
    pub fn contains(&self, name: &str) -> bool {
        self.modules.contains_key(name)
    }

    /// 获取已缓存的着色器
    pub fn get(&self, name: &str) -> Option<&ShaderModule> {
        self.modules.get(name)
    }

    /// 清除缓存
    pub fn clear(&mut self) {
        self.modules.clear();
    }

    /// 移除指定着色器
    pub fn remove(&mut self, name: &str) -> Option<ShaderModule> {
        self.modules.remove(name)
    }

    /// 缓存大小
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader::ShaderStage;

    #[test]
    fn test_shader_cache_basic() {
        let mut cache = ShaderCache::new();
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);

        let source = ShaderSource::new("test", "fn main() {}", ShaderStage::Vertex);
        let _timestamp = cache.get_or_compile(source);

        assert!(!cache.is_empty());
        assert_eq!(cache.len(), 1);
        assert!(cache.contains("test"));
    }

    #[test]
    fn test_shader_cache_get() {
        let mut cache = ShaderCache::new();
        let source = ShaderSource::new("test", "fn main() {}", ShaderStage::Vertex);
        cache.get_or_compile(source);

        let module = cache.get("test");
        assert!(module.is_some());
        assert_eq!(module.unwrap().name(), "test");
    }

    #[test]
    fn test_shader_cache_remove() {
        let mut cache = ShaderCache::new();
        let source = ShaderSource::new("test", "fn main() {}", ShaderStage::Vertex);
        cache.get_or_compile(source);

        assert!(cache.contains("test"));
        let removed = cache.remove("test");
        assert!(removed.is_some());
        assert!(!cache.contains("test"));
    }

    #[test]
    fn test_shader_cache_clear() {
        let mut cache = ShaderCache::new();
        cache.get_or_compile(ShaderSource::new(
            "test1",
            "fn main() {}",
            ShaderStage::Vertex,
        ));
        cache.get_or_compile(ShaderSource::new(
            "test2",
            "fn main() {}",
            ShaderStage::Fragment,
        ));

        assert_eq!(cache.len(), 2);
        cache.clear();
        assert_eq!(cache.len(), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn test_shader_cache_reuse() {
        let mut cache = ShaderCache::new();
        let source1 = ShaderSource::new("test", "fn main() {}", ShaderStage::Vertex);
        let time1 = cache.get_or_compile(source1);

        // 再次获取相同名称的着色器，应该返回缓存的版本
        let source2 =
            ShaderSource::new("test", "fn main() { /* different */ }", ShaderStage::Vertex);
        let time2 = cache.get_or_compile(source2);

        // 时间戳应该相同，说明使用了缓存
        assert_eq!(time1, time2);
    }
}
