//! 原Cook命中重验同次作者源；统一产物不能以缓存自述代替来源证明。
use super::*;

pub(super) fn validate(
    bytes: &[u8],
    dependencies: &[AssetId],
    project: Option<(&Path, &crate::ImportedSourceProof)>,
) -> XorResult<()> {
    let payload: MaterialPayload =
        serde_json::from_slice(bytes).map_err(|e| XorError::message(e.to_string()))?;
    payload.validate_cooked_program()?;
    let (root, proof) =
        project.ok_or_else(|| XorError::message("材质Cook缓存必须在原项目上下文重验主源及外源"))?;
    let ids = crate::AssetIdentityStore::open(root)?;
    if dependency_ids(&payload, Some(&ids)) != dependencies {
        return Err(XorError::message("缓存材质依赖与实际payload/项目身份不同"));
    }
    // 冷资产缓存验证复用同一捕获/派生，不进入热帧；收费非实际RSS证明。
    let (expected, captured) = source::capture(
        &root.join(&proof.main.project_path),
        Some(root),
        Some(&ids),
        bytes.len() as u64,
    )?;
    if &captured != proof || expected != payload {
        return Err(XorError::message("缓存artifact与同次XMT/代码实际字节不同"));
    }
    Ok(())
}
