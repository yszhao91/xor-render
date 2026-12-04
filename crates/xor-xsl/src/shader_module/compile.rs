//! 完整原生Module入口；不复用Surface业务守卫，不为失败代码另换解释器。
use super::{ShaderModuleDiagnostic as Diagnostic, ShaderModuleDiagnosticKind as Kind, *};
use std::sync::Arc;

/// 解析、验证并反射完整WGSL Module，保全部作者阶段、资源和override。
/// 至少需要一个入口。无阶段的作者库使用独立的 compile_shader_library。
/// 结果只证明语言合同；Host须在实际设备上再次核验绑定、特化值和执行/资源预算。
pub fn compile_shader_module(
    source: &str,
    filename: &str,
    options: &ShaderModuleOptions,
) -> Result<Arc<CompiledShaderModule>, Diagnostic> {
    compile_owned(source, filename, options).map(Arc::new)
}

pub(super) fn compile_owned(
    source: &str,
    filename: &str,
    options: &ShaderModuleOptions,
) -> Result<CompiledShaderModule, Diagnostic> {
    compile_checked(source, filename, options, true)
}

/// 两种作者资产共用解析、布局、验证及预算。Library 另有独立导出资格。
pub(super) fn compile_checked(
    source: &str,
    filename: &str,
    options: &ShaderModuleOptions,
    executable: bool,
) -> Result<CompiledShaderModule, Diagnostic> {
    let fail = |kind, message| Diagnostic::at(source, filename, 0, kind, message);
    limits::check_source(source, &options.limits).map_err(|message| fail(Kind::Budget, message))?;
    let module = naga_core::parse(source, options.target.capabilities()).map_err(|error| {
        let offset = parse_error_offset(source, &error);
        Diagnostic::at(
            source,
            filename,
            offset,
            Kind::Parse,
            format!("WGSL模块解析失败：{}", error.message()),
        )
    })?;
    limits::check_module(&module, &options.limits)
        .map_err(|message| fail(Kind::Budget, message))?;
    let source_arc: Arc<str> = Arc::from(source);
    let metadata = Arc::new(
        layout::capture(
            source_arc.clone(),
            &module,
            options.target.capabilities(),
            &options.limits,
        )
        .map_err(|error| error.diagnostic(source, filename))?,
    );
    let layouts = layout::project(&module, &metadata, layout::LayoutPhase::Author)
        .map_err(|error| error.diagnostic(source, filename))?;
    let module =
        layout::normalize(module, &layouts).map_err(|error| error.diagnostic(source, filename))?;
    let ir_items = limits::check_module(&module, &options.limits)
        .map_err(|message| fail(Kind::Budget, message))?;
    let info = naga_core::validate(&module, options.target.capabilities()).map_err(|error| {
        Diagnostic::at(
            source,
            filename,
            super::diagnostic::validation_offset(source, &module, &error),
            Kind::Validation,
            format!("Naga语义验证失败：{}", cause_chain(error.as_inner())),
        )
    })?;
    uniformity::validate_module(&module).map_err(|(span, message)| {
        Diagnostic::at(
            source,
            filename,
            span.to_range().map_or(0, |range| range.start),
            Kind::Validation,
            message,
        )
    })?;
    if executable && module.entry_points.is_empty() {
        return Err(fail(
            Kind::Stage,
            "通用Module需要真实阶段入口；无阶段源码使用显式Library入口",
        ));
    }
    let reflection = reflection::reflect(&module, &info, ir_items, &layouts)
        .map_err(|message| Diagnostic::at(source, filename, 0, Kind::Reflection, message))?;
    Ok(CompiledShaderModule {
        source: source_arc,
        digest: identity::digest(source, options.target),
        target: options.target,
        reflection,
        _module: module,
        layout: metadata,
    })
}
