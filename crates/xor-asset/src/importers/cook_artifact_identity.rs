//! 编译进producer的实际源码和固定依赖身份；不是schema/profile版本别名。
use sha2::{Digest, Sha256};
mod sources;
pub(super) fn fingerprint(
    domain: &[u8],
    settings: &[u8],
    encoder: Option<[u8; 32]>,
) -> Option<[u8; 32]> {
    let dependency_lock = super::cook_dependency_identity::digest()?;
    let mut h = Sha256::new();
    h.update(b"XOR-BUILTIN-COOK-PRODUCER/2\0");
    h.update(domain);
    h.update((settings.len() as u64).to_le_bytes());
    h.update(settings);
    // Cargo.lock固定Rust库版本；源码摘要覆盖过滤/Mikk/codec/严格validation的实际逻辑。
    static FIXED: std::sync::OnceLock<[u8; 32]> = std::sync::OnceLock::new();
    h.update(FIXED.get_or_init(|| {
        let mut fixed = Sha256::new();
        sources::feed(&mut fixed);
        fixed.update(b"XOR-CONSUMER-CARGO-LOCK-SHA256/1\0");
        fixed.update(dependency_lock);
        fixed.update(include_bytes!("../asset_id.rs"));
        fixed.update(include_bytes!("../clearcoat.rs"));
        fixed.update(include_bytes!("../specular.rs"));
        fixed.update(include_bytes!("../specular/parameters.rs"));
        fixed.update(include_bytes!("../specular/author.rs"));
        fixed.update(include_bytes!("../specular/coordinates.rs"));
        fixed.update(include_bytes!("../specular/samplers.rs"));
        fixed.update(include_bytes!("../specular/textures.rs"));
        fixed.update(include_bytes!("../texture_coordinates.rs"));
        fixed.update(include_bytes!("../texture_sampler.rs"));
        fixed.update(include_bytes!("../clearcoat/coordinates.rs"));
        fixed.update(include_bytes!("../clearcoat/parameters.rs"));
        fixed.update(include_bytes!("../clearcoat/samplers.rs"));
        fixed.update(include_bytes!("../clearcoat/tests.rs"));
        fixed.update(include_bytes!("../clearcoat/textures.rs"));
        fixed.update(include_bytes!("../../Cargo.toml"));
        fixed.finalize().into()
    }));
    if let Some(value) = encoder {
        h.update([1]);
        h.update(value);
    } else {
        h.update([0]);
    }
    Some(h.finalize().into())
}
pub(super) fn no_dependencies(values: &[crate::AssetId]) -> xor_base::XorResult<()> {
    if !values.is_empty() {
        return Err(xor_base::XorError::message("产物伪造了Importer实际依赖"));
    }
    Ok(())
}
