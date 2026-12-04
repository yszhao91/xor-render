//! 摘要包含算法/目录/原字节；冷边界使用，稳定帧不扫描。
use sha2::{Digest, Sha256};
pub(super) fn fingerprint() -> [u8; 32] {
    Sha256::digest(b"XOR-NORMAL-MOMENTS/1:source-rgba8-plusY-unit-f64;direct-source-integer-area;raw-m-Q;f16-rne;ztrace;flags31;normalize-eps1e-24").into()
}
pub(super) fn source(extent: [u32; 2], bytes: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"XOR-NORMAL-SOURCE/1\0");
    for size in extent {
        hash.update(size.to_le_bytes());
    }
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
    hash.finalize().into()
}
pub(super) fn moments<'a>(
    provenance: &super::NormalMomentProvenance,
    mips: impl IntoIterator<Item = (u32, u32, [&'a [u8]; 2])>,
) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"XOR-NORMAL-MOMENT-PAYLOAD/1\0");
    hash.update(provenance.version.to_le_bytes());
    for size in provenance.source_extent {
        hash.update(size.to_le_bytes());
    }
    hash.update([
        u8::from(provenance.source_y == crate::TextureNormalY::Negative),
        provenance.flags.bits(),
    ]);
    hash.update(provenance.source_digest);
    hash.update(provenance.author_mips_digest);
    hash.update(provenance.algorithm_fingerprint);
    for (width, height, planes) in mips {
        hash.update(width.to_le_bytes());
        hash.update(height.to_le_bytes());
        for plane in planes {
            hash.update((plane.len() as u64).to_le_bytes());
            hash.update(plane);
        }
    }
    hash.finalize().into()
}
