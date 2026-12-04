//! 复用同一计数、Naga与一致性Owner；当前remapper未保持的语义明确拒绝。
use super::*;
use crate::shader_module::{ir, limits, naga_core, uniformity};
use std::collections::BTreeSet;
pub(crate) fn qualify(module: &naga::Module) -> Result<()> {
    if !module.diagnostic_filters.is_empty() {
        return Err(fail(
            Kind::Unsupported,
            "IR链接尚未保持diagnostic filter scope",
        ));
    }
    if module.types.iter().any(|(_, ty)| {
        matches!(
            ty.inner,
            naga::TypeInner::Array {
                size: naga::ArraySize::Pending(_),
                ..
            } | naga::TypeInner::BindingArray {
                size: naga::ArraySize::Pending(_),
                ..
            }
        )
    }) || module
        .entry_points
        .iter()
        .any(|entry| entry.workgroup_size_overrides.is_some())
    {
        return Err(fail(
            Kind::Unsupported,
            "IR链接尚未重映射Pending/入口override句柄",
        ));
    }
    Ok(())
}
pub(super) fn request(request: &LinkRequest<'_>, extra: &[AdditionalSource<'_>]) -> Result<()> {
    let mut count = 0usize;
    for module in [request.left, request.right]
        .into_iter()
        .chain(extra.iter().map(|source| source.module))
    {
        qualify(module)?;
        count = count
            .checked_add(ir::ir_items(module))
            .filter(|count| *count <= request.limits.max_ir_items.min(limits::MAX_IR_ITEMS))
            .ok_or_else(|| fail(Kind::Budget, "作者与宿主联合IR超额"))?;
    }
    let mut imports = BTreeSet::new();
    for binding in request.bindings {
        if !imports.insert(binding.import) {
            return Err(fail(Kind::Reflection, "同一真实函数导入被重复绑定"));
        }
        for function in [binding.import, binding.implementation] {
            request
                .module(function.side, extra)
                .ok_or_else(|| fail(Kind::Reflection, "函数来源不在链接目录中"))?
                .functions
                .try_get(function.handle)
                .map_err(|_| fail(Kind::Reflection, "函数handle不属于声明的输入IR"))?;
        }
    }
    for root in request.roots {
        request
            .module(root.side, extra)
            .ok_or_else(|| fail(Kind::Reflection, "显式保留根来源不在链接目录中"))?
            .functions
            .try_get(root.handle)
            .map_err(|_| fail(Kind::Reflection, "显式保留根不属于输入IR"))?;
    }
    for pair in request.shared_types {
        request
            .left
            .types
            .get_handle(pair.left)
            .map_err(|_| fail(Kind::Reflection, "左共享类型越界"))?;
        request
            .right
            .types
            .get_handle(pair.right)
            .map_err(|_| fail(Kind::Reflection, "右共享类型越界"))?;
    }
    Ok(())
}
pub(super) fn checked(
    module: &naga::Module,
    request: &LinkRequest<'_>,
    sources: &source::SourceTable<'_>,
) -> Result<()> {
    limits::check_module(module, &request.limits).map_err(|e| fail(Kind::Budget, e))?;
    naga_core::validate(module, request.target.capabilities()).map_err(|error| {
        let span = error
            .spans()
            .map(|(span, _)| *span)
            .filter(|span| span.is_defined())
            .min_by_key(|span| span.to_range().map_or(usize::MAX, |range| range.len()))
            .unwrap_or(naga::Span::UNDEFINED);
        sources.diagnostic(
            span,
            Kind::Validation,
            format!(
                "链接IR语义验证失败：{}",
                crate::shader_module::cause_chain(error.as_inner())
            ),
        )
    })?;
    uniformity::validate_module(module)
        .map_err(|(span, message)| sources.diagnostic(span, Kind::Validation, message))?;
    Ok(())
}
