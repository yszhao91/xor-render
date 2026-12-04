//! 作者静态代理森林：数据与结构门独立于 GPU，来源证明由冷资产编译生成。
mod error;
mod forest;
mod types;

pub use error::CanvasHlodError;
pub(crate) use forest::validate_groups;
pub use types::{CanvasHlodGroup, CanvasHlodSourceProof};

/// 校验整份作者森林；源暂时缺失或尚无 proof 留给实际冷资格判定，不压掉合法原件。
pub fn validate_hlod_groups<Coordinate>(
    scene: &super::CanvasSceneSnapshot<Coordinate>,
) -> Result<(), CanvasHlodError> {
    validate_groups(&scene.hlod_groups)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::hlod_author_forest_requires_atomic_membership_and_preserves_legacy_scene;
