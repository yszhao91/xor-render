//! 所有原件create-new先保存，SHA针对实际字节，不以summary替代原始行。
use super::model::Artifact;
use sha2::{Digest, Sha256};

pub(super) fn save(label: &str, extension: &str, bytes: &[u8]) -> Artifact {
    super::super::super::image::save(label, extension, bytes);
    Artifact {
        label: label.into(),
        extension: extension.into(),
        bytes: bytes.len(),
        sha256: format!("{:x}", Sha256::digest(bytes)),
    }
}

pub(super) fn json(label: &str, value: &impl serde::Serialize) -> Artifact {
    save(
        label,
        "json",
        &serde_json::to_vec_pretty(value).expect("诊断可序列化"),
    )
}
