//! 两种后端表示共享同一次Host准备与IR链接；没有Renderer自建writer或作者源码回拼。
use super::*;
use crate::native_wgsl::NativeWgslProgram;
use crate::shader_module::{ShaderModuleTarget, link};
mod portable;
/// 从原作者IR与可信Host构造同一实际PSO模块；不包含Device或缓存发布。
pub fn link_host(
    program: &NativeWgslProgram,
    host: &str,
    bindings: &SurfaceHostBindings,
    target: ShaderModuleTarget,
    limits: SurfaceHostLimits,
) -> Result<naga::Module> {
    let prepared = prepare::prepare(program, host, target, limits)?;
    linked(program, host, bindings, target, limits, &prepared.module)
}
/// Web等文本后端沿同IR做受控导出；writer/精确保真能力不足为Unsupported，不能静默改布局。
pub fn link_host_wgsl(
    program: &NativeWgslProgram,
    host: &str,
    bindings: &SurfaceHostBindings,
    target: ShaderModuleTarget,
    limits: SurfaceHostLimits,
) -> Result<String> {
    let mut prepared = prepare::prepare(program, host, target, limits)?;
    let module = linked(program, host, bindings, target, limits, &prepared.module)?;
    let offset = program
        .module_source_bytes
        .checked_add(1)
        .ok_or_else(|| fail(Kind::Budget, "Host来源偏移溢出"))?;
    prepared
        .metadata
        .shift_ir_spans(offset)
        .map_err(|e| e.diagnostic(host, "Surface可信Host"))?;
    portable::emit(&module, &prepared, target, limits)
}
fn linked(
    program: &NativeWgslProgram,
    host: &str,
    bindings: &SurfaceHostBindings,
    target: ShaderModuleTarget,
    limits: SurfaceHostLimits,
    prepared: &naga::Module,
) -> Result<naga::Module> {
    if !program.reflection().resources.is_empty() {
        return Err(fail(
            Kind::Unsupported,
            "当前Surface未接作者额外资源绑定，不能借固定槽伪造",
        ));
    }
    let bindings = bindings::resolve(program, prepared, bindings)?;
    link::link(link::LinkRequest {
        left: &program._module,
        right: prepared,
        sources: [
            link::SourceMap {
                text: program.author_source(),
                label: "Surface作者原文",
                span_bytes: program.module_source_bytes,
            },
            link::SourceMap {
                text: host,
                label: "Surface可信Host",
                span_bytes: host.len(),
            },
        ],
        roots: &bindings.roots,
        bindings: &bindings.functions,
        shared_types: &bindings.types,
        target,
        limits: limits.quota(),
    })
}
