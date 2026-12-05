//! 历史源码入口的最小适配；全部WGSL语言验证与产物归xor-xsl唯一Owner。
//! 本层不创建GPU Shader/PSO，不实现第二个解析器或优化器。
use crate::shader::{ShaderModule, ShaderSource, ShaderStage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use xor_base::{XorError, XorResult};
use xor_xsl::shader_module::{CompiledShaderModule, ShaderModuleStage, compile_shader_module};

/// Shader 编译选项
#[derive(Debug, Clone)]
pub struct ShaderCompileOptions {
    /// 历史意图字段；此入口不控制设备优化，实际产物合同见编译收据/警告。
    pub optimize: bool,
    /// 历史意图字段；此入口不生成设备调试二进制。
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
    /// 历史CPU源码记录；真正语言产物为`program`。
    pub module: ShaderModule,
    /// 原XSL Owner验证并反射的不可变IR产物；GPU能力和PSO仍由设备Owner核验。
    pub program: Arc<CompiledShaderModule>,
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
    /// 本适配不持有第二份产物缓存，因此此项保持0；生产复用由原Owner诊断。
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

        // 语法/类型/阶段由同一权威核校验；不再使用contains假装编译成功。
        let program = match self.validate(&processed_source) {
            Ok(program) => program,
            Err(error) => {
                self.stats.error_count += 1;
                return Err(error);
            }
        };

        // 创建编译后的模块
        let module = ShaderModule::new(processed_source);

        self.stats.success_count += 1;

        Ok(ShaderCompileResult {
            module,
            program,
            warnings: vec![
                "此入口只准备语言IR；optimize/debug_info不控制GPU驱动，PSO由生产Owner创建".into(),
            ],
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
        let mut processed = String::with_capacity(source.source.len());
        let mut rest = source.source.as_str();
        // 单次扫描、字面替换；不让HashMap遍历顺序决定递归宏展开与产物身份。
        while let Some((prefix, suffix)) = rest.split_once("${") {
            processed.push_str(prefix);
            let Some((key, tail)) = suffix.split_once('}') else {
                processed.push_str("${");
                rest = suffix;
                break;
            };
            if let Some(value) = self.options.defines.get(key) {
                processed.push_str(value);
            } else {
                processed.push_str("${");
                processed.push_str(key);
                processed.push('}');
            }
            rest = tail;
        }
        processed.push_str(rest);

        Ok(ShaderSource {
            name: source.name.clone(),
            source: processed,
            stage: source.stage,
        })
    }

    /// 校验通用Module，不套Surface专用政策；以反射判断真实作者入口阶段。
    fn validate(&self, source: &ShaderSource) -> XorResult<Arc<CompiledShaderModule>> {
        if !self.options.include_paths.is_empty() {
            return Err(XorError::message(
                "该历史入口不解析include；请使用xor-xsl的ShaderLibrary接口",
            ));
        }
        let program = compile_shader_module(&source.source, &source.name, &Default::default())
            .map_err(|error| XorError::message(error.to_string()))?;
        let stage = match source.stage {
            ShaderStage::Vertex => ShaderModuleStage::Vertex,
            ShaderStage::Fragment => ShaderModuleStage::Fragment,
            ShaderStage::Compute => ShaderModuleStage::Compute,
        };
        if !program
            .reflection()
            .entries
            .iter()
            .any(|entry| entry.stage == stage)
        {
            return Err(XorError::message(format!("模块没有真实的{stage:?}入口")));
        }
        Ok(program)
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
