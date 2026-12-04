//! V15动态源只进入原payload银行；metadata保存唯一owner编号。
mod encoding;
mod plan;
mod validation;
pub(in crate::production::asset_package) use encoding::{encoded_len, write};
pub(in crate::production::asset_package) use plan::AnimationPlan;
pub(in crate::production::asset_package) use validation::validate_all;

use super::super::{RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits};
use xor_asset::ModelImportLimits;

pub(super) fn codec_limits(limits: Limits) -> ModelImportLimits {
    let original = ModelImportLimits::default();
    ModelImportLimits {
        max_output_bytes: original.max_output_bytes.min(limits.max_payload_bytes),
        max_working_bytes: original
            .max_working_bytes
            .min(limits.max_decoded_payload_bytes),
        max_json_bytes: original.max_json_bytes.min(limits.max_total_string_bytes),
        max_records: original.max_records.min(limits.max_blob_records),
        ..original
    }
}

fn overflow() -> Error {
    Error::invalid("动画bank", "", "计数或字节溢出")
}
fn invalid(reason: impl std::fmt::Display) -> Error {
    Error::invalid("动画bank", "", reason)
}

const MAGIC: &[u8; 8] = b"XORANM01";

const MORPH_MAGIC: &[u8; 8] = b"XORANM02";
