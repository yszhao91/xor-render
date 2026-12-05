//! 同次捕获证明的冷验证；路径/联合限额/摘要共用，不进入渲染帧。
mod capture;
mod paths;
mod query;
mod transaction;
mod validation;

pub(super) use transaction::{import_verified, import_verified_retained};
pub(crate) use validation::validate_shape;
pub use validation::verify_imported_source_proof;

/// 没有扩展证明的旧Importer仅缓存已前后hash的实际主源，不改变其旧receipt。
pub(in crate::import_pipeline) fn cache_main(
    root: &std::path::Path,
    path: &std::path::Path,
    before: (u64, [u8; 32]),
) -> xor_base::XorResult<crate::ImportedSourceProof> {
    Ok(crate::ImportedSourceProof {
        main: crate::ImportedSourceDependency {
            project_path: paths::project_path(root, path)?,
            bytes: before.0,
            sha256: before.1,
        },
        external: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
