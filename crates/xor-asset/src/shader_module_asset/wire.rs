//! 仅携可重编译WGSL的有界派生wire；反射和IR始终由共同核重新证明。
use super::ShaderModuleLanguage;
use xor_base::{XorError, XorResult};
use xor_xsl::shader_module::{CompiledShaderModule, ShaderModuleTarget};

pub(crate) const MAX_SOURCE_BYTES: u64 = xor_xsl::MAX_SOURCE_BYTES as u64;
pub(crate) const MAX_WIRE_BYTES: u64 = MAX_SOURCE_BYTES + 85;
const MAGIC: &[u8; 8] = b"XORMOD01";
const HEADER: usize = 85;

pub(crate) struct Artifact<'a> {
    pub language: ShaderModuleLanguage,
    pub target: ShaderModuleTarget,
    pub compiler: [u8; 32],
    pub digest: [u8; 32],
    pub source: &'a str,
}

pub(crate) fn encode(
    language: ShaderModuleLanguage,
    module: &CompiledShaderModule,
) -> XorResult<Vec<u8>> {
    encode_parts(
        language,
        module.target(),
        xor_xsl::shader_module::compiler_fingerprint(),
        module.digest(),
        module.source(),
    )
}

pub(super) fn encode_parts(
    language: ShaderModuleLanguage,
    target: ShaderModuleTarget,
    compiler: [u8; 32],
    digest: [u8; 32],
    source: &str,
) -> XorResult<Vec<u8>> {
    if source.len() as u64 > MAX_SOURCE_BYTES {
        return Err(fail("生成Module源超额"));
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(HEADER + source.len())
        .map_err(|_| fail("wire分配失败"))?;
    bytes.extend_from_slice(MAGIC);
    bytes.push(match language {
        ShaderModuleLanguage::Python => 0,
        ShaderModuleLanguage::Wgsl => 1,
    });
    bytes.extend_from_slice(&target.naga29_bits().to_le_bytes());
    bytes.extend_from_slice(&compiler);
    bytes.extend_from_slice(&digest);
    bytes.extend_from_slice(&(source.len() as u32).to_le_bytes());
    bytes.extend_from_slice(source.as_bytes());
    Ok(bytes)
}

pub(crate) fn decode(bytes: &[u8]) -> XorResult<Artifact<'_>> {
    if bytes.len() < HEADER || bytes.len() as u64 > MAX_WIRE_BYTES || &bytes[..8] != MAGIC {
        return Err(fail("派生版本或长度无效"));
    }
    let language = match bytes[8] {
        0 => ShaderModuleLanguage::Python,
        1 => ShaderModuleLanguage::Wgsl,
        _ => return Err(fail("派生语言无效")),
    };
    let target =
        ShaderModuleTarget::from_naga29_bits(u64::from_le_bytes(bytes[9..17].try_into().unwrap()))
            .map_err(|e| fail(e.to_string()))?;
    let length = u32::from_le_bytes(bytes[81..85].try_into().unwrap()) as usize;
    if length != bytes.len() - HEADER {
        return Err(fail("派生源长度不同"));
    }
    let source = std::str::from_utf8(&bytes[HEADER..]).map_err(|_| fail("派生源不是UTF-8"))?;
    Ok(Artifact {
        language,
        target,
        compiler: bytes[17..49].try_into().unwrap(),
        digest: bytes[49..81].try_into().unwrap(),
        source,
    })
}

pub(crate) fn fail(message: impl std::fmt::Display) -> XorError {
    XorError::message(format!("Module资产：{message}"))
}
