//! 受控WGSL表示复用既有typed+规范布局守卫；不是第二套布局/特化算法。
use super::*;
use crate::shader_module::{check_export_layout, layout, naga_core};
use std::sync::Arc;
pub(super) fn emit(
    module: &naga::Module,
    host: &prepare::PreparedHost,
    target: ShaderModuleTarget,
    limits: SurfaceHostLimits,
) -> Result<String> {
    let before =
        layout::project(module, &host.metadata, layout::LayoutPhase::Author).map_err(|e| {
            fail(
                Kind::Unsupported,
                format!("链接后Host规范布局投影失败：{e:?}"),
            )
        })?;
    let info = naga_core::validate(module, target.capabilities())
        .map_err(|e| fail(Kind::Validation, e.to_string()))?;
    let source =
        naga::back::wgsl::write_string(module, &info, naga::back::wgsl::WriterFlags::empty())
            .map_err(|e| fail(Kind::Unsupported, format!("Surface IR不能导出WGSL：{e}")))?;
    let quota = limits.quota();
    if source.len() > quota.max_source_bytes {
        return Err(fail(Kind::Budget, "Surface派生WGSL超过既有Host额度"));
    }
    let parsed = naga_core::parse(&source, target.capabilities()).map_err(|e| {
        fail(
            Kind::Unsupported,
            format!("Surface IR导出WGSL不能重解析：{}", e.message()),
        )
    })?;
    let metadata = layout::capture_profile(
        Arc::from(source.as_str()),
        &parsed,
        target.capabilities(),
        &quota,
        quota.max_source_bytes,
    )
    .map_err(|e| e.diagnostic(&source, "Surface派生WGSL"))?;
    let table = layout::project(&parsed, &metadata, layout::LayoutPhase::Author)
        .map_err(|e| e.diagnostic(&source, "Surface派生WGSL"))?;
    if module
        .entry_points
        .iter()
        .map(|e| (&e.name, e.stage))
        .ne(parsed.entry_points.iter().map(|e| (&e.name, e.stage)))
    {
        return Err(fail(
            Kind::Unsupported,
            "Surface导出改变实际入口stage/name，不能绑定错误PSO",
        ));
    }
    check_export_layout(module, &parsed, |a, b| {
        layout::check_type(module, &before, a, &table, b)
    })
    .map_err(|e| {
        fail(
            Kind::Unsupported,
            format!("Surface导出不能保持原Host布局：{e}"),
        )
    })?;
    naga_core::validate(&parsed, target.capabilities())
        .map_err(|e| fail(Kind::Unsupported, format!("Surface派生WGSL验证失败：{e}")))?;
    crate::shader_module::uniformity::validate_module(&parsed)
        .map_err(|(_, e)| fail(Kind::Unsupported, e))?;
    Ok(source)
}
