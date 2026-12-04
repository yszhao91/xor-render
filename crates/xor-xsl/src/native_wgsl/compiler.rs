//! 冷编译不运行作者代码；同一基线能力检查原模块和符号隔离后的发射模块。
use super::{diagnostic::NativeWgslDiagnosticKind as Kind, *};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// 编译固定`material`库函数，保留原生控制流，不经过MaterialGraph。
/// 导数经共同一致性检查；禁止discard、额外entry point及未授权资源，实际资源仍须最终链接验证。
/// 此函数不证明GPU循环终止或运行成本；Naga解析有递归额度，调用方仍须提供足够的工作线程栈。
pub fn compile(
    source: &str,
    filename: &str,
    options: &NativeWgslOptions,
) -> Result<Arc<NativeWgslProgram>, NativeWgslDiagnostic> {
    let fail = |kind, message| NativeWgslDiagnostic::at(source, filename, 0, kind, message);
    if source.len() > options.limits.max_source_bytes.min(MAX_SOURCE_BYTES)
        || options.resources.len() > 32
    {
        return Err(fail(Kind::Budget, "原生WGSL源码或资源授权目录超额".into()));
    }
    // ABI置于作者之后，保留WGSL开头指令位置及作者字节偏移；WGSL允许前向类型引用。
    let linked = format!(
        "{source}\n{}\n{}\n{}",
        abi_source(),
        intrinsics::source(),
        parameter_imports::source(&options.interface)
    );
    let module = parse(&linked).map_err(|e| {
        // 重定义等错误同时标记追加ABI和原声明，优先最窄作者标签，不能夹到作者EOF。
        let offset = crate::shader_module::parse_error_offset(source, &e);
        NativeWgslDiagnostic::at(
            source,
            filename,
            offset,
            Kind::Parse,
            format!("原生WGSL解析失败：{}", e.message()),
        )
    })?;
    let material = validation::contract(&module, source, filename, options)?;
    abi::validate_layout(&module).map_err(|message| fail(Kind::Signature, message))?;
    intrinsics::validate(&module, source.len()).map_err(|message| fail(Kind::Resource, message))?;
    parameter_imports::validate(&module, source.len(), &options.interface)
        .map_err(|message| fail(Kind::Resource, message))?;
    let ir_items = reflection::ir_items(&module);
    if ir_items > options.limits.max_ir_items.min(budget::MAX_IR_ITEMS) {
        return Err(fail(Kind::Budget, "原生WGSL的实际IR目录超额".into()));
    }
    let info = validate(&module).map_err(|e| diagnostic::naga_validation(source, filename, &e))?;
    validation::fragment(&module, &info, material, source, filename)?;
    uniformity::validate(&module, material).map_err(|(span, message)| {
        NativeWgslDiagnostic::at(
            source,
            filename,
            span.to_range().map_or(0, |r| r.start),
            Kind::Validation,
            message,
        )
    })?;
    let reflection = reflection::reflect(&module, &info, material, ir_items, &options.interface);
    let mut hash = Sha256::new();
    hash.update(compiler_fingerprint());
    hash.update(source.as_bytes());
    hash.update(options.interface.canonical_digest());
    let mut resources = options.resources.clone();
    resources.sort_by_key(|r| (r.group, r.binding));
    for resource in resources {
        hash.update(resource.group.to_le_bytes());
        hash.update(resource.binding.to_le_bytes());
        hash.update([match resource.kind {
            NativeWgslResourceKind::Texture2dFloat => 0,
            NativeWgslResourceKind::Sampler => 1,
        }]);
    }
    let digest = hash.finalize().into();
    let mask = super::mask::compile(&module, &info, material, digest, source, filename, options)?;
    let emission =
        emission::emit(module.clone(), material, digest, &options.interface).and_then(|emission| {
            if emission
                .source
                .len()
                .saturating_add(mask.as_ref().map_or(0, |mask| mask.source.len()))
                > options
                    .limits
                    .max_emitted_bytes
                    .min(budget::MAX_EMITTED_BYTES)
            {
                Err("原生WGSL portable发射源码超额".into())
            } else {
                Ok(emission)
            }
        });
    Ok(Arc::new(NativeWgslProgram {
        source: Arc::from(source),
        digest,
        reflection,
        mask,
        emission,
        interface: options.interface.clone(),
        material,
        module_source_bytes: linked.len(),
        _module: module,
    }))
}

pub(super) fn parse(source: &str) -> Result<naga::Module, naga::front::wgsl::ParseError> {
    crate::shader_module::naga_core::parse(source, surface_capabilities())
}

pub(super) fn validate(
    module: &naga::Module,
) -> Result<naga::valid::ModuleInfo, Box<naga::WithSpan<naga::valid::ValidationError>>> {
    crate::shader_module::naga_core::validate(module, surface_capabilities())
}

/// Surface库的冷语义准入支持WGSL核心f32半精度打包；不启用f16类型/语言扩展。
/// 这不是Device授权，最终link_host/portable仍按真实ShaderModuleTarget完整复验。
fn surface_capabilities() -> naga::valid::Capabilities {
    naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32
}
