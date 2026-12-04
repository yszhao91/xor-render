//! 正式冻结1024 RGBE源，只用原Importer/publicCtor；不重新生成字段或另做解码。
use super::*;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use xor_asset::EnvironmentImporter;

pub(super) const SOURCE_SHA: &str =
    "aab96d69441c40e210de47f523f71834129de8cac2211e485162224b33bf6cae";
pub(super) fn request(revision: u64) -> EnvironmentPrepareRequest {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../process/evidence/renderer/R1-HDR-IBL-2026-10-02-INPUTS-R1/direction-gray-default-1024x512.hdr",
    );
    let raw = std::fs::read(&path).expect("必须提供原冻结1024HDR，不使用小源或新生成fallback");
    assert_eq!(raw.len(), 226472);
    assert_eq!(format!("{:x}", Sha256::digest(&raw)), SOURCE_SHA);
    EnvironmentPrepareRequest::new(
        crate::production::EnvironmentAssetKey {
            namespace: "e40-gpu".into(),
            key: "lighting".into(),
        },
        revision,
        path,
    )
}
pub(super) fn synchronous(input: &EnvironmentPrepareRequest) -> RenderEnvironmentAsset {
    let payload =
        EnvironmentImporter::load_payload(&input.path, &input.settings, &input.context).unwrap();
    RenderEnvironmentAsset::from_payload(
        input.asset_key.namespace.clone(),
        input.asset_key.key.clone(),
        input.revision,
        payload,
    )
    .unwrap()
}
pub(super) fn compare(actual: &RenderEnvironmentAsset, expected: &RenderEnvironmentAsset) {
    assert_eq!((actual.width(), actual.height()), (1024, 512));
    assert_eq!(actual.asset_key(), expected.asset_key());
    assert_eq!(actual.revision(), expected.revision());
    assert_eq!(actual.content_id(), expected.content_id());
    assert_eq!(actual.rgba16f_le(), expected.rgba16f_le());
    assert_eq!(actual.rgba32f().len(), expected.rgba32f().len());
    for (actual, expected) in actual.rgba32f().iter().zip(expected.rgba32f()) {
        assert_eq!(actual.map(f32::to_bits), expected.map(f32::to_bits));
    }
    assert_eq!(actual.quantization(), expected.quantization());
    assert_eq!(actual.metadata(), expected.metadata());
    assert_eq!(actual.metadata().exposure_values(), &[0.5, 6.0]);
    assert_eq!(actual.metadata().exposure_product(), 3.0);
}
