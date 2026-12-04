//! Cook缓存与离源发布共用同一派生程序验证；反射/IR只在本次冷编译窗口存在。
use super::{CheckedModule, ShaderModuleLanguage, wire};
use xor_base::XorResult;
use xor_xsl::shader_module::{ShaderModuleLimits, ShaderModuleOptions, ShaderModuleTarget};

pub(crate) fn profile(
    bytes: &[u8],
    language: ShaderModuleLanguage,
    target: ShaderModuleTarget,
) -> XorResult<wire::Artifact<'_>> {
    let artifact = wire::decode(bytes)?;
    if artifact.language != language
        || artifact.target != target
        || artifact.compiler != xor_xsl::shader_module::compiler_fingerprint()
    {
        return Err(wire::fail("派生用途/目标/编译器身份不同"));
    }
    Ok(artifact)
}

pub(crate) fn validate(
    bytes: &[u8],
    language: ShaderModuleLanguage,
    target: ShaderModuleTarget,
    limits: ShaderModuleLimits,
    filename: &str,
) -> XorResult<CheckedModule> {
    let artifact = profile(bytes, language, target)?;
    let module = xor_xsl::shader_module::compile_shader_module(
        artifact.source,
        filename,
        &ShaderModuleOptions { target, limits },
    )
    .map_err(wire::fail)?;
    if module.digest() != artifact.digest {
        return Err(wire::fail("派生程序语义摘要不同"));
    }
    Ok(CheckedModule {
        digest: module.digest(),
        reflection: module.reflection().clone(),
        library: None,
    })
}
