//! 独立producer实际源码身份；不将schema/profile名称当完整算法摘要。
use sha2::{Digest, Sha256};
pub(super) fn fingerprint() -> Option<[u8; 32]> {
    let common = crate::importers::cook_artifact_identity::fingerprint(
        b"radiance-rgbe-lightmap01-nondirectional-e-over-pi-v1",
        b"preserve-linear",
        None,
    )?;
    static VALUE: std::sync::OnceLock<[u8; 32]> = std::sync::OnceLock::new();
    Some(*VALUE.get_or_init(|| {
        let mut hash = Sha256::new();
        hash.update(common);
        for source in [
            include_bytes!("../lightmap.rs").as_slice(),
            include_bytes!("identity.rs").as_slice(),
            include_bytes!("manifest.rs").as_slice(),
            include_bytes!("limits.rs").as_slice(),
            include_bytes!("payload.rs").as_slice(),
            include_bytes!("codec.rs").as_slice(),
            include_bytes!("codec/probe.rs").as_slice(),
            include_bytes!("codec/encoding.rs").as_slice(),
            include_bytes!("cook_importer.rs").as_slice(),
            include_bytes!("cook_importer/options.rs").as_slice(),
            include_bytes!("cook_importer/capture.rs").as_slice(),
            include_bytes!("../environment/radiance_image.rs").as_slice(),
        ] {
            hash.update((source.len() as u64).to_le_bytes());
            hash.update(source);
        }
        hash.finalize().into()
    }))
}
