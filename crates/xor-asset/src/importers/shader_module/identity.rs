//! 资产适配实现与唯一语言核共同决定producer身份，不在本层复制核心源码目录。
use sha2::{Digest, Sha256};
pub(super) fn fingerprint() -> Option<[u8; 32]> {
    let mut h = Sha256::new();
    h.update(b"xor-shader-module-asset/2\0");
    h.update(super::super::cook_artifact_identity::fingerprint(
        b"shader-module",
        b"source-v1",
        None,
    )?);
    for source in [
        include_str!("../shader_module.rs"),
        include_str!("source.rs"),
        include_str!("library.rs"),
        include_str!("../../shader_module_asset/library.rs"),
        include_str!("../../shader_module_asset/library_set.rs"),
        include_str!("identity.rs"),
        include_str!("../../shader_module_asset/wire.rs"),
        include_str!("../../shader_module_asset/validation.rs"),
    ] {
        let normalized = source.replace("\r\n", "\n");
        h.update((normalized.len() as u64).to_le_bytes());
        h.update(normalized.as_bytes());
    }
    h.update(xor_xsl::compiler_fingerprint());
    h.update(xor_xsl::shader_module::compiler_fingerprint());
    Some(h.finalize().into())
}
