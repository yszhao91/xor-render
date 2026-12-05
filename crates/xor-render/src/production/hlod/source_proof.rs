//! 作者操作的冷来源证明；只在显式捕获/冷验证时扫描实际内容。
mod assets;
mod cache;
#[cfg(any(feature = "wgpu-backend", test))]
pub(crate) use cache::{cached_object_digest, HlodAssetDigests};
mod context;
mod material;
mod objects;
use super::hash::{CanonicalHash, HashError};
use crate::canvas_scene::{CanvasHlodError, CanvasHlodSourceProof, CanvasSceneSnapshot};
use crate::production::{CompiledMaterialLibrary, RenderAssetSnapshot};
use context::SourceContext;

/// 借同一作者Scene及实际资产捕获静态代理来源。
///
/// f32源精确提升为f64再摘要；f64源在localize前验证，不能与其f32量化结果互换。
/// 默认使用原冷几何准备额度；该函数不生成代理，也不证明代理逼近质量。
pub fn capture_hlod_source_proof<Coordinate: Copy + Into<f64>>(
    scene: &CanvasSceneSnapshot<Coordinate>,
    assets: &RenderAssetSnapshot,
    group_id: &str,
) -> Result<CanvasHlodSourceProof, CanvasHlodError> {
    let limit = crate::production::ProductionRendererConfig::default().geometry_budget_bytes;
    context::preflight(scene, assets, limit)?;
    // 复用原解析器的继承规则；不建立第二份持久材质库。
    let materials = crate::production::asset_package::validate_snapshot_for_scene(assets)
        .map_err(|_| invalid("资产目录", "原资产联合预算或内容预检失败"))?;
    capture_with_library(scene, assets, &materials, group_id, limit)
}

pub(crate) fn capture_with_library<Coordinate: Copy + Into<f64>>(
    scene: &CanvasSceneSnapshot<Coordinate>,
    assets: &RenderAssetSnapshot,
    materials: &CompiledMaterialLibrary,
    group_id: &str,
    limit: u64,
) -> Result<CanvasHlodSourceProof, CanvasHlodError> {
    crate::canvas_scene::validate_hlod_groups(scene)?;
    context::preflight(scene, assets, limit)?;
    let mut context = SourceContext::new(scene, assets, materials, limit)?;
    let start = scene
        .hlod_groups
        .iter()
        .position(|g| g.id == group_id)
        .ok_or_else(|| invalid(group_id, "作者组不存在"))?;
    let tree = super::proof_tree::HlodProofTree::build(
        &scene.hlod_groups,
        |id| context.object_digest(id),
        limit,
    )?;
    let digest = tree
        .digest(start)
        .ok_or_else(|| invalid(group_id, "组或子组来源不可证明"))?;
    Ok(CanvasHlodSourceProof {
        version: CanvasHlodSourceProof::VERSION,
        digest,
    })
}

pub(super) fn invalid(id: &str, reason: &'static str) -> CanvasHlodError {
    CanvasHlodError::InvalidSource {
        object_id: id.into(),
        reason,
    }
}
pub(super) fn map_hash(error: HashError) -> CanvasHlodError {
    match error {
        HashError::Limit { required, limit } => CanvasHlodError::CapacityExceeded {
            resource: "来源摘要工作",
            required,
            limit,
        },
        HashError::Unsupported => invalid("来源摘要", "作者数据无法按已知规范结构摘要"),
    }
}

/// 使用调用方实际冷准备额度验证整片森林；返回派生资格，不持另一份f64来源。
pub fn verify_hlod_source_proofs<C: Copy + Into<f64>>(
    scene: &CanvasSceneSnapshot<C>,
    assets: &RenderAssetSnapshot,
    limit: u64,
) -> Result<Vec<bool>, CanvasHlodError> {
    crate::canvas_scene::validate_hlod_groups(scene)?;
    // 无作者森林的世界发布沿旧路径，不冷扫描无关资产或编译材质库。
    if scene.hlod_groups.is_empty() {
        return Ok(Vec::new());
    }
    context::preflight(scene, assets, limit)?;
    let materials = crate::production::asset_package::validate_snapshot_for_scene(assets)
        .map_err(|_| invalid("资产目录", "原资产联合预算或内容预检失败"))?;
    let mut context = SourceContext::new(scene, assets, &materials, limit)?;
    let tree = super::proof_tree::HlodProofTree::build(
        &scene.hlod_groups,
        |id| context.object_digest(id),
        limit,
    )?;
    let mut flags = Vec::new();
    flags
        .try_reserve_exact(scene.hlod_groups.len())
        .map_err(|_| CanvasHlodError::AllocationFailed("绝对来源资格"))?;
    flags.extend(scene.hlod_groups.iter().enumerate().map(|(i, g)| {
        g.source_proof.is_some_and(|proof| {
            proof.version == CanvasHlodSourceProof::VERSION && tree.digest(i) == Some(proof.digest)
        })
    }));
    Ok(flags)
}
/// 作者组目录只在显式冷事务摘要；实例快路径不能吞新森林或证明修订。
#[cfg(feature = "wgpu-backend")]
pub(crate) fn directory_digest<C>(
    scene: &CanvasSceneSnapshot<C>,
    limit: u64,
) -> Result<[u8; 32], CanvasHlodError> {
    let mut used = 0;
    let mut hash = CanonicalHash::new(&mut used, limit);
    hash.value(&scene.hlod_groups).map_err(map_hash)?;
    Ok(hash.finish())
}
