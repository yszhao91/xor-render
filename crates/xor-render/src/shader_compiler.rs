/// Shader 编译器
///
/// 提供 WGSL shader 编译、验证和优化功能
use crate::shader::{ShaderModule, ShaderSource, ShaderStage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use xor_base::{XorError, XorResult};

/// Shader 编译选项
#[derive(Debug, Clone)]
pub struct ShaderCompileOptions {
    /// 是否启用优化
    pub optimize: bool,
    /// 是否生成调试信息
    pub debug_info: bool,
    /// 预处理器定义
    pub defines: HashMap<String, String>,
    /// Include 路径
    pub include_paths: Vec<PathBuf>,
}

impl Default for ShaderCompileOptions {
    fn default() -> Self {
        Self {
            optimize: true,
            debug_info: false,
            defines: HashMap::new(),
            include_paths: Vec::new(),
        }
    }
}

/// Shader 编译结果
#[derive(Debug)]
pub struct ShaderCompileResult {
    /// 编译后的模块
    pub module: ShaderModule,
    /// 编译警告
    pub warnings: Vec<String>,
    /// 依赖的文件列表
    pub dependencies: Vec<PathBuf>,
}

/// Shader 编译器
pub struct ShaderCompiler {
    /// 编译选项
    options: ShaderCompileOptions,
    /// 编译统计
    stats: CompilerStats,
}

/// 编译统计信息
#[derive(Debug, Clone, Default)]
pub struct CompilerStats {
    /// 编译次数
    pub compile_count: usize,
    /// 成功次数
    pub success_count: usize,
    /// 失败次数
    pub error_count: usize,
    /// 缓存命中次数
    pub cache_hits: usize,
}

impl ShaderCompiler {
    /// 创建编译器
    pub fn new() -> Self {
        Self {
            options: ShaderCompileOptions::default(),
            stats: CompilerStats::default(),
        }
    }

    /// 使用自定义选项创建编译器
    pub fn with_options(options: ShaderCompileOptions) -> Self {
        Self {
            options,
            stats: CompilerStats::default(),
        }
    }

    /// 编译 shader
    pub fn compile(&mut self, source: ShaderSource) -> XorResult<ShaderCompileResult> {
        self.stats.compile_count += 1;

        // 预处理：处理 defines
        let processed_source = self.preprocess(&source)?;

        // 验证 shader 语法
        self.validate(&processed_source)?;

        // 创建编译后的模块
        let module = ShaderModule::new(processed_source);

        self.stats.success_count += 1;

        Ok(ShaderCompileResult {
            module,
            warnings: Vec::new(),
            dependencies: Vec::new(),
        })
    }

    /// 从文件编译 shader
    pub fn compile_from_file(
        &mut self,
        path: &Path,
        stage: ShaderStage,
    ) -> XorResult<ShaderCompileResult> {
        let source = ShaderSource::from_path(path, stage)
            .map_err(|e| XorError::io("shader_compiler", e.to_string()))?;

        let mut result = self.compile(source)?;
        result.dependencies.push(path.to_path_buf());

        Ok(result)
    }

    /// 预处理 shader 源码
    fn preprocess(&self, source: &ShaderSource) -> XorResult<ShaderSource> {
        let mut processed = source.source.clone();

        // 处理 defines
        for (key, value) in &self.options.defines {
            let pattern = format!("${{{}}}", key);
            processed = processed.replace(&pattern, value);
        }

        Ok(ShaderSource {
            name: source.name.clone(),
            source: processed,
            stage: source.stage,
        })
    }

    /// 验证 shader 语法
    fn validate(&self, source: &ShaderSource) -> XorResult<()> {
        // 基础语法检查
        if source.source.is_empty() {
            return Err(XorError::message("Shader source is empty"));
        }

        // 检查必需的入口点
        match source.stage {
            ShaderStage::Vertex => {
                if !source.source.contains("@vertex") {
                    return Err(XorError::message(
                        "Vertex shader missing @vertex entry point",
                    ));
                }
            }
            ShaderStage::Fragment => {
                if !source.source.contains("@fragment") {
                    return Err(XorError::message(
                        "Fragment shader missing @fragment entry point",
                    ));
                }
            }
            ShaderStage::Compute => {
                if !source.source.contains("@compute") {
                    return Err(XorError::message(
                        "Compute shader missing @compute entry point",
                    ));
                }
            }
        }

        Ok(())
    }

    /// 获取编译统计
    pub fn stats(&self) -> &CompilerStats {
        &self.stats
    }

    /// 重置统计
    pub fn reset_stats(&mut self) {
        self.stats = CompilerStats::default();
    }

    /// 设置编译选项
    pub fn set_options(&mut self, options: ShaderCompileOptions) {
        self.options = options;
    }

    /// 获取编译选项
    pub fn options(&self) -> &ShaderCompileOptions {
        &self.options
    }
}

impl Default for ShaderCompiler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
