//! 已有微验证仅调用生产唯一IR链接核，不常驻第二个test-only remapper。
use super::*;
use crate::shader_module::{limits, link, naga_core};
pub(crate) fn linked_probe(
    author: &str,
    host: &str,
    quota: ShaderModuleLimits,
) -> Result<naga::Module> {
    let parse = |source: &str, label: &str| -> Result<naga::Module> {
        limits::check_source(source, &quota)
            .map_err(|e| ShaderModuleDiagnostic::at(source, label, 0, Kind::Budget, e))?;
        let module = naga_core::parse(source, naga::valid::Capabilities::empty()).map_err(|e| {
            ShaderModuleDiagnostic::at(
                source,
                label,
                crate::shader_module::parse_error_offset(source, &e),
                Kind::Parse,
                e.message(),
            )
        })?;
        link::qualify(&module)?;
        naga_core::validate(&module, naga::valid::Capabilities::empty()).map_err(|e| {
            ShaderModuleDiagnostic::at(source, label, 0, Kind::Validation, e.to_string())
        })?;
        Ok(module)
    };
    let left = parse(author, "作者微验证.wgsl")?;
    let right = parse(host, "宿主微验证.wgsl")?;
    if !left.entry_points.is_empty() || !left.global_variables.is_empty() {
        return Err(ShaderModuleDiagnostic::at(
            author,
            "作者微验证.wgsl",
            0,
            Kind::Unsupported,
            "微验证作者仅限纯库",
        ));
    }
    let find = |module: &naga::Module, name: &str| {
        module
            .functions
            .iter()
            .find(|(_, f)| f.name.as_deref() == Some(name))
            .map(|(h, _)| h)
    };
    let exported = find(&left, EXPORT).ok_or_else(|| {
        ShaderModuleDiagnostic::at(author, "作者微验证.wgsl", 0, Kind::Stage, "作者导出缺失")
    })?;
    let bridge = find(&right, BRIDGE).ok_or_else(|| {
        ShaderModuleDiagnostic::at(host, "宿主微验证.wgsl", 0, Kind::Stage, "可信bridge缺失")
    })?;
    let author_root = link::FunctionRef {
        side: link::Side::Left,
        handle: exported,
    };
    let bindings = [link::FunctionBind {
        import: link::FunctionRef {
            side: link::Side::Right,
            handle: bridge,
        },
        implementation: author_root,
    }];
    link::link(link::LinkRequest {
        left: &left,
        right: &right,
        sources: [
            link::SourceMap {
                text: author,
                label: "作者微验证.wgsl",
                span_bytes: author.len(),
            },
            link::SourceMap {
                text: host,
                label: "宿主微验证.wgsl",
                span_bytes: host.len(),
            },
        ],
        roots: &[author_root],
        bindings: &bindings,
        shared_types: &[],
        target: crate::shader_module::ShaderModuleTarget::baseline(),
        limits: quota,
    })
}
