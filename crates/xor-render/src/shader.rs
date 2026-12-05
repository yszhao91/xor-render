/// 中文说明：着色器阶段枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderStage {
    Vertex,
    Fragment,
    Compute,
}

/// 中文说明：着色器源码
#[derive(Debug, Clone)]
pub struct ShaderSource {
    /// 着色器名称
    pub name: String,
    /// WGSL 源码
    pub source: String,
    /// 着色器阶段
    pub stage: ShaderStage,
}

impl ShaderSource {
    pub fn new(name: impl Into<String>, source: impl Into<String>, stage: ShaderStage) -> Self {
        Self {
            name: name.into(),
            source: source.into(),
            stage,
        }
    }

    /// 从文件路径创建着色器源码
    pub fn from_path(
        path: impl AsRef<std::path::Path>,
        stage: ShaderStage,
    ) -> std::io::Result<Self> {
        let path = path.as_ref();
        let source = std::fs::read_to_string(path)?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unnamed")
            .to_string();
        Ok(Self::new(name, source, stage))
    }
}

/// 历史CPU源码记录；不是`wgpu::ShaderModule`，不证明语法有效或已经编译。
#[derive(Debug)]
pub struct ShaderModule {
    /// 着色器源码
    pub source: ShaderSource,
    /// 首次创建记录的时间；历史字段名保留，不是编译性能或成功回执。
    pub compiled_at: web_time::SystemTime,
}

impl ShaderModule {
    pub fn new(source: ShaderSource) -> Self {
        Self {
            source,
            compiled_at: web_time::SystemTime::now(),
        }
    }

    pub fn name(&self) -> &str {
        &self.source.name
    }

    pub fn stage(&self) -> ShaderStage {
        self.source.stage
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shader_source_creation() {
        let source = ShaderSource::new("test", "fn main() {}", ShaderStage::Vertex);
        assert_eq!(source.name, "test");
        assert_eq!(source.source, "fn main() {}");
        assert_eq!(source.stage, ShaderStage::Vertex);
    }

    #[test]
    fn test_shader_module_creation() {
        let source = ShaderSource::new("test", "fn main() {}", ShaderStage::Fragment);
        let module = ShaderModule::new(source);
        assert_eq!(module.name(), "test");
        assert_eq!(module.stage(), ShaderStage::Fragment);
    }

    #[test]
    fn test_shader_stages() {
        assert_ne!(ShaderStage::Vertex, ShaderStage::Fragment);
        assert_ne!(ShaderStage::Fragment, ShaderStage::Compute);
        assert_eq!(ShaderStage::Vertex, ShaderStage::Vertex);
    }
}
