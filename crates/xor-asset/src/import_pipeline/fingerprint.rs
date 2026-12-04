//! 严格Cook的主源及同次导入结果指纹；不冒充完整外部依赖图证明。
use super::{ImportOptions, ImportedSourceProof};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use xor_base::{XorError, XorResult};

#[cfg(test)]
pub(super) fn source(path: &Path, limit: u64) -> XorResult<[u8; 32]> {
    source_info(path, limit).map(|(_, digest)| digest)
}

pub(super) fn source_info(path: &Path, limit: u64) -> XorResult<(u64, [u8; 32])> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| XorError::message(format!("读取Cook主源失败: {e}")))?;
    let size = file
        .metadata()
        .map_err(|e| XorError::message(e.to_string()))?
        .len();
    if size > limit {
        return Err(XorError::message("Cook主源超过字节限额"));
    }
    let mut hasher = Sha256::new();
    let mut bytes = 0_u64;
    let mut buffer = [0_u8; 65_536];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|e| XorError::message(e.to_string()))?;
        if count == 0 {
            break;
        }
        bytes = bytes
            .checked_add(count as u64)
            .ok_or_else(|| XorError::message("Cook主源大小溢出"))?;
        if bytes > limit {
            return Err(XorError::message("Cook主源增长超过限额"));
        }
        hasher.update(&buffer[..count]);
    }
    Ok((bytes, hasher.finalize().into()))
}

pub(super) fn receipt(
    source: [u8; 32],
    profile: &str,
    options: &ImportOptions,
    data: &[u8],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"xor-imported-payload-v1:");
    hasher.update(source);
    feed(&mut hasher, profile.as_bytes());
    // force/thumbnail是执行方式，不改变实际生产载荷的语义修订。
    hasher.update([options.compression_quality.unwrap_or(80)]);
    let mut metadata = options.metadata.iter().collect::<Vec<_>>();
    metadata.sort_by(|a, b| a.0.cmp(b.0));
    for (key, value) in metadata {
        feed(&mut hasher, key.as_bytes());
        feed(&mut hasher, value.as_bytes());
    }
    feed(&mut hasher, data);
    format!("cook-v1:{:x}", hasher.finalize())
}

fn feed(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

/// 无proof保持旧指纹逐字节；新proof将所用外文件身份加入实际载荷修订。
pub(super) fn receipt_with_proof(
    source: [u8; 32],
    profile: &str,
    options: &ImportOptions,
    data: &[u8],
    proof: Option<&ImportedSourceProof>,
) -> String {
    let legacy = receipt(source, profile, options, data);
    let Some(proof) = proof else { return legacy };
    let mut hasher = Sha256::new();
    hasher.update(b"xor-imported-source-proof-v1:\0");
    feed(&mut hasher, legacy.as_bytes());
    let mut external = proof.external.iter().collect::<Vec<_>>();
    external.sort_by(|a, b| a.project_path.cmp(&b.project_path));
    hasher.update((external.len() as u64).to_le_bytes());
    for entry in std::iter::once(&proof.main).chain(external) {
        feed(&mut hasher, entry.project_path.as_bytes());
        hasher.update(entry.bytes.to_le_bytes());
        hasher.update(entry.sha256);
    }
    format!("cook-source-v1:{:x}", hasher.finalize())
}
