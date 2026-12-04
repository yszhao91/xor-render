//! 沿既有真实glTF/BIN/PNG和Cook入口，不手造统计证明。
use super::super::*;
use super::static_fixture::Fixture;
use crate::TextureNormalStatistics;
use sha2::{Digest, Sha256};
pub(super) fn settings() -> ModelImportSettings {
    ModelImportSettings {
        normal_statistics: TextureNormalStatistics::MomentsV1,
        ..Default::default()
    }
}
pub(super) fn imported(f: &Fixture) -> crate::import_pipeline::ImportedSourceOutput {
    f.import(settings()).unwrap()
}
pub(super) fn version(bytes: &[u8]) -> u16 {
    u16::from_le_bytes(bytes[8..10].try_into().unwrap())
}
pub(super) fn metadata(bytes: &[u8]) -> (usize, serde_json::Value) {
    let n = u64::from_le_bytes(bytes[10..18].try_into().unwrap()) as usize;
    (58 + n, serde_json::from_slice(&bytes[58..58 + n]).unwrap())
}
pub(super) fn statistics_bank(bytes: &[u8]) -> std::ops::Range<usize> {
    let (base, value) = metadata(bytes);
    value["images"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|image| {
            let start = base + image["bank"]["offset"].as_u64().unwrap() as usize;
            let end = start + image["bank"]["bytes"].as_u64().unwrap() as usize;
            bytes[start..end]
                .starts_with(b"XORTEX13")
                .then_some(start..end)
        })
        .unwrap()
}
pub(super) fn refresh(bytes: &mut [u8]) {
    let digest = Sha256::digest(&bytes[58..]);
    bytes[26..58].copy_from_slice(&digest);
}
