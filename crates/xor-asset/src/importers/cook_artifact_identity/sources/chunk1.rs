//! 固定编译源摘要，不读取运行时作者文件。
use sha2::{Digest, Sha256};
pub(super) fn feed(h: &mut Sha256) {
    h.update(include_bytes!("../../texture_importer/roles.rs"));
    h.update(include_bytes!("../../texture_importer/roles/build.rs"));
    h.update(include_bytes!("../../texture_importer/roles/capture.rs"));
    h.update(include_bytes!("../../texture_importer/roles/plan.rs"));
    h.update(include_bytes!(
        "../../texture_importer/roles/legacy_work.rs"
    ));
    h.update(include_bytes!(
        "../../texture_importer/roles/payload_plan.rs"
    ));
    h.update(include_bytes!("../../texture_importer/settings.rs"));
    h.update(include_bytes!("../../texture_mip.rs"));
    h.update(include_bytes!("../../texture_mip/alpha.rs"));
    h.update(include_bytes!("../../texture_mip/metadata.rs"));
    h.update(include_bytes!("../../texture_mip/types.rs"));
    h.update(include_bytes!("../../texture_mip/validation.rs"));
    h.update(include_bytes!("../../texture_payload.rs"));
    h.update(include_bytes!("../../texture_payload/codec.rs"));
    h.update(include_bytes!("../../texture_payload/codec/read_plan.rs"));
    h.update(include_bytes!("../../texture_payload/codec/reader.rs"));
    h.update(include_bytes!("../../texture_payload/codec/writer.rs"));
}
