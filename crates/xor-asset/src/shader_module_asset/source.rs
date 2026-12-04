//! 作者源已经由原Proof Owner捕获；两种材质用途和独立Module共用此编译/封套核。
use super::{CheckedModule, ShaderModuleLanguage, wire};
use xor_base::XorResult;
use xor_xsl::shader_module::ShaderModuleOptions;

// 原Cook联合门的资产策略费用，不是共同核内存上界、allocator/RSS或持久IR租约。
// 实际IR/入口/资源限额仍由共同核检查；AST/Naga瞬时分配峰值尚未测量。
pub(crate) fn logical_working_bytes(limits: xor_xsl::shader_module::ShaderModuleLimits) -> u64 {
    let defaults = xor_xsl::shader_module::ShaderModuleLimits::default();
    let ir = limits.max_ir_items.min(defaults.max_ir_items) as u64;
    let source = (limits.max_source_bytes as u64).min(wire::MAX_SOURCE_BYTES);
    // 饱和结果由原joint门拒绝，不能回绕成小费用。
    ir.saturating_mul(256)
        .saturating_add(source.saturating_mul(32))
}

pub(crate) fn compile_captured(
    source: &str,
    filename: &str,
    language: ShaderModuleLanguage,
    options: ShaderModuleOptions,
) -> XorResult<(Vec<u8>, CheckedModule)> {
    let module = match language {
        ShaderModuleLanguage::Python => {
            xor_xsl::frontend::compile_python_module(source, filename, &options)
                .map_err(wire::fail)?
        }
        ShaderModuleLanguage::Wgsl => {
            xor_xsl::shader_module::compile_shader_module(source, filename, &options)
                .map_err(wire::fail)?
        }
    };
    let bytes = wire::encode(language, &module)?;
    let checked = CheckedModule {
        digest: module.digest(),
        reflection: module.reflection().clone(),
        library: None,
    };
    Ok((bytes, checked))
}
