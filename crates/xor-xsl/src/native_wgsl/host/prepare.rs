//! Host只解析一次，复用原Core布局捕获/归一；作者IR只借用不重解析或复制正文。
use super::*;
use crate::native_wgsl::NativeWgslProgram;
use crate::shader_module::{ShaderModuleTarget, layout, link, naga_core};
use std::sync::Arc;
pub(super) struct PreparedHost {
    pub module: naga::Module,
    pub metadata: layout::LayoutMetadata,
}
pub(super) fn prepare(
    program: &NativeWgslProgram,
    source: &str,
    target: ShaderModuleTarget,
    limits: SurfaceHostLimits,
) -> Result<PreparedHost> {
    let quota = limits.quota();
    if program
        .author_source()
        .len()
        .checked_add(source.len())
        .is_none_or(|size| size > quota.max_source_bytes)
    {
        return Err(fail(
            Kind::Budget,
            "作者原文与可信Host联合文本超过既有1MiB/调用额度",
        ));
    }
    let module = naga_core::parse(source, target.capabilities()).map_err(|error| {
        crate::shader_module::ShaderModuleDiagnostic::at(
            source,
            "Surface可信Host",
            crate::shader_module::parse_error_offset(source, &error),
            Kind::Parse,
            error.message(),
        )
    })?;
    link::qualify(&module)?;
    // 公共作者compile仍是64KiB；这个内部profile仅接已被上方联合额度准入的Host。
    let metadata = layout::capture_profile(
        Arc::from(source),
        &module,
        target.capabilities(),
        &quota,
        quota.max_source_bytes,
    )
    .map_err(|error| error.diagnostic(source, "Surface可信Host"))?;
    let layouts = layout::project(&module, &metadata, layout::LayoutPhase::Author)
        .map_err(|error| error.diagnostic(source, "Surface可信Host"))?;
    let module = layout::normalize(module, &layouts)
        .map_err(|error| error.diagnostic(source, "Surface可信Host"))?;
    // 源IR资格依然由原完整flags/capability validator证明，不借remapper跳过Host合法性。
    naga_core::validate(&module, target.capabilities()).map_err(|error| {
        fail(
            Kind::Validation,
            format!(
                "Surface Host语义验证失败：{}",
                crate::shader_module::cause_chain(error.as_inner())
            ),
        )
    })?;
    Ok(PreparedHost { module, metadata })
}
