//! 可信阶段IR只在Core内构造；互操作只借用，不能从wire或外部IR伪造准入产物。
use crate::shader_module::{
    CompiledShaderModule, ShaderModuleDiagnostic as Diagnostic, ShaderModuleDiagnosticKind as Kind,
    ShaderModuleLimits, ShaderModuleOptions, ShaderModuleReflection, ShaderModuleStage,
    ShaderModuleTarget, compile,
};
use std::sync::Arc;

/// 已完成单入口特化、目标验证、一致性、预算及反射的临时阶段；不拥有GPU或缓存。
#[derive(Debug)]
pub struct SpecializedShaderStage {
    pub(super) module: naga::Module,
    pub(super) info: naga::valid::ModuleInfo,
    pub(super) source: Arc<str>,
    pub(super) target: ShaderModuleTarget,
    pub(super) digest: [u8; 32],
    pub(super) reflection: ShaderModuleReflection,
    pub(super) limits: ShaderModuleLimits,
    pub(super) layout: Arc<crate::shader_module::layout::LayoutMetadata>,
}
impl SpecializedShaderStage {
    /// 原作者入口名；构造核已保证唯一entry，未经过writer重命名。
    pub fn entry(&self) -> &str {
        &self.reflection.entries[0].name
    }
    pub fn stage(&self) -> ShaderModuleStage {
        self.reflection.entries[0].stage
    }
    pub fn target(&self) -> ShaderModuleTarget {
        self.target
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn reflection(&self) -> &ShaderModuleReflection {
        &self.reflection
    }
    /// 与原编译产物共享的辅助布局工作回执，不深复制作者源或元数据。
    pub fn layout_work(&self) -> crate::shader_module::ShaderModuleLayoutWork {
        self.layout.work()
    }
    /// 固定Naga29的只读互操作；Host须再过真实Device校验，不得长期另存IR银行。
    pub fn naga29_module(&self) -> &naga::Module {
        &self.module
    }

    /// 可失败的portable WGSL导出，同一语义身份不依赖writer是否能表达匿名可变类型。
    /// 仍完整重解析及共同验证；返回source()只指真实派生WGSL，不冒原作者行列。
    pub fn into_wgsl(self) -> Result<Arc<CompiledShaderModule>, Diagnostic> {
        let entry = self.entry().to_owned();
        let stage = self.module.entry_points[0].stage;
        let source = super::emission::emit(&self.module, &self.info, &entry, self.target).map_err(
            |message| {
                Diagnostic::at(
                    &self.source,
                    super::pipeline::INPUT_SOURCE,
                    0,
                    Kind::Unsupported,
                    message,
                )
            },
        )?;
        let mut program = compile::compile_owned(
            &source,
            "<shader-module-specialized.wgsl>",
            &ShaderModuleOptions {
                target: self.target,
                limits: self.limits,
            },
        )?;
        let [actual] = program._module.entry_points.as_slice() else {
            return Err(Diagnostic::at(
                &source,
                "<shader-module-specialized.wgsl>",
                0,
                Kind::Stage,
                "导出结果不是单入口Module",
            ));
        };
        if actual.name != entry || actual.stage != stage || !program._module.overrides.is_empty() {
            return Err(Diagnostic::at(
                &source,
                "<shader-module-specialized.wgsl>",
                0,
                Kind::Stage,
                "导出的作者入口或override消解不符合合同",
            ));
        }
        let before_layout = crate::shader_module::layout::project(
            &self.module,
            &self.layout,
            crate::shader_module::layout::LayoutPhase::Specialized,
        )
        .map_err(|error| error.diagnostic(&source, "<shader-module-specialized.wgsl>"))?;
        let after_layout = crate::shader_module::layout::project(
            &program._module,
            &program.layout,
            crate::shader_module::layout::LayoutPhase::Author,
        )
        .map_err(|error| error.diagnostic(&source, "<shader-module-specialized.wgsl>"))?;
        super::layout_equivalence::check_with(&self.module, &program._module, |a, b| {
            crate::shader_module::layout::check_type(
                &self.module,
                &before_layout,
                a,
                &after_layout,
                b,
            )
        })
        .map_err(|message| {
            Diagnostic::at(
                &source,
                "<shader-module-specialized.wgsl>",
                0,
                Kind::Unsupported,
                format!("WGSL导出暂不能保持原typed布局：{message}；原Native IR阶段仍合法"),
            )
        })?;
        program.digest = self.digest;
        Ok(Arc::new(program))
    }
}
