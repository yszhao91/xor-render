//! 特化前后均沿同一目标/一致性/预算Owner验证，不信任Naga内部宽能力复验。
use super::{ShaderModuleOverrideValue, SpecializedShaderStage, effective, normalize, resolved};
use crate::shader_module::{
    CompiledShaderModule, ShaderModuleDiagnostic as Diagnostic, ShaderModuleDiagnosticKind as Kind,
    ShaderModuleLimits, diagnostic, identity, layout, limits, naga_core, reflection, uniformity,
};
use std::sync::Arc;

pub(super) const INPUT_SOURCE: &str = "<shader-module-input.wgsl>";

/// 选择作者入口并解出全部可达override；source()返回真实派生WGSL且保作者入口名。
/// 返回物只证明CPU语言准入，Host仍须核验真实设备、绑定、工作组及Dispatch资源预算。
pub fn specialize_shader_module(
    program: &CompiledShaderModule,
    entry: &str,
    overrides: &[ShaderModuleOverrideValue],
    limits: ShaderModuleLimits,
) -> Result<Arc<CompiledShaderModule>, Diagnostic> {
    specialize_shader_stage(program, entry, overrides, limits)?.into_wgsl()
}

/// 唯一单入口特化核；返回可信只读IR，不要求WGSL writer能表达所有合法匿名类型。
/// 这不是GPU资格；Host仍须以真实Device验证资源、阶段和执行额度。
pub fn specialize_shader_stage(
    program: &CompiledShaderModule,
    entry: &str,
    overrides: &[ShaderModuleOverrideValue],
    limits: ShaderModuleLimits,
) -> Result<SpecializedShaderStage, Diagnostic> {
    let fail =
        |kind, message: String| Diagnostic::at(program.source(), INPUT_SOURCE, 0, kind, message);
    limits::check_source(program.source(), &limits)
        .map_err(|message| fail(Kind::Budget, message.into()))?;
    limits::check_module(&program._module, &limits)
        .map_err(|message| fail(Kind::Budget, message.into()))?;
    let selected = program
        ._module
        .entry_points
        .iter()
        .find(|candidate| candidate.name == entry)
        .ok_or_else(|| fail(Kind::Stage, format!("未知作者阶段入口：{entry}")))?;
    let stage = selected.stage;
    let constants = normalize::constants(&program._module, overrides)
        .map_err(|message| fail(Kind::Validation, message))?;
    let original_info = naga_core::validate(&program._module, program.target.capabilities())
        .map_err(|error| fail(Kind::Validation, diagnostic::cause_chain(error.as_inner())))?;
    let (module, _) = naga::back::pipeline_constants::process_overrides(
        &program._module,
        &original_info,
        Some((stage, entry)),
        &constants,
    )
    .map_err(|error| fail(Kind::Validation, format!("override特化失败：{error}")))?;
    // Naga返回已裁到选中entry的override目录及求值后init；先投影身份，再退役该目录。
    let effective =
        effective::encode(&module).map_err(|message| fail(Kind::Validation, message))?;
    let module =
        resolved::finish(module.into_owned()).map_err(|message| fail(Kind::Validation, message))?;
    let layouts = layout::project(&module, &program.layout, layout::LayoutPhase::Specialized)
        .map_err(|error| error.diagnostic(program.source(), INPUT_SOURCE))?;
    let module = layout::normalize(module, &layouts)
        .map_err(|error| error.diagnostic(program.source(), INPUT_SOURCE))?;
    let ir_items = limits::check_module(&module, &limits)
        .map_err(|message| fail(Kind::Budget, message.into()))?;
    let [actual] = module.entry_points.as_slice() else {
        return Err(fail(Kind::Stage, "特化IR必须恰有一个阶段入口".into()));
    };
    if actual.name != entry || actual.stage != stage || !module.overrides.is_empty() {
        return Err(fail(
            Kind::Stage,
            "特化IR的作者入口或override消解不符合合同".into(),
        ));
    }
    let info = naga_core::validate(&module, program.target.capabilities()).map_err(|error| {
        Diagnostic::at(
            program.source(),
            INPUT_SOURCE,
            diagnostic::validation_offset(program.source(), &module, &error),
            Kind::Validation,
            format!(
                "特化后目标语义验证失败：{}",
                diagnostic::cause_chain(error.as_inner())
            ),
        )
    })?;
    uniformity::validate_module(&module).map_err(|(span, message)| {
        Diagnostic::at(
            program.source(),
            INPUT_SOURCE,
            span.to_range().map_or(0, |r| r.start),
            Kind::Validation,
            message,
        )
    })?;
    let reflection = reflection::reflect(&module, &info, ir_items, &layouts)
        .map_err(|message| fail(Kind::Reflection, message))?;
    Ok(SpecializedShaderStage {
        module,
        info,
        source: program.source.clone(),
        target: program.target,
        digest: identity::specialized_digest(program.digest, entry, &effective),
        reflection,
        limits,
        layout: program.layout.clone(),
    })
}
