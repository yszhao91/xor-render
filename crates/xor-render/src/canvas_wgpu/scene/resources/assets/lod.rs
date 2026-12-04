//! 链准入先于纹理预留；current已接受目录与本次desired必须分开。
use crate::canvas_wgpu::{CanvasRenderError, scene::mesh::ResolvedMeshLods};
use crate::production::{
    MeshLodAssetCatalog, RenderAssetSnapshot, RenderMeshLodChain, RenderMeshLodValidationError,
    validate_lod_chain_identities,
};

pub(in crate::canvas_wgpu::scene) fn plan_lods(
    accepted: &[RenderMeshLodChain],
    assets: &RenderAssetSnapshot,
    enabled: bool,
) -> Result<ResolvedMeshLods, CanvasRenderError> {
    validate_lod_chain_identities(accepted, &assets.mesh_lods).map_err(error)?;
    let catalog = MeshLodAssetCatalog::new(&assets.meshes, &assets.mesh_lods).map_err(error)?;
    let mut resolved = ResolvedMeshLods::new();
    for chain in &assets.mesh_lods {
        // off仍验证链与实际同材质引用；只在effective on存/装配全部层。
        if let Some(lods) = catalog.resolve(&chain.base_mesh_key).map_err(error)? {
            if enabled {
                resolved.insert(chain.base_mesh_key.clone(), lods);
            }
        }
    }
    Ok(resolved)
}

pub(in crate::canvas_wgpu::scene) fn error(
    error: RenderMeshLodValidationError,
) -> CanvasRenderError {
    // 不丢错误类别；当前Canvas错误未加LOD专项，Root可在最终集成按同一reason映射。
    let reason = match error {
        RenderMeshLodValidationError::EmptyKey => "LOD网格键为空",
        RenderMeshLodValidationError::DuplicateMeshKey => "LOD目录重复网格键",
        RenderMeshLodValidationError::DuplicateBaseChain => "同原网格存在多条LOD链",
        RenderMeshLodValidationError::DuplicateLevel => "LOD链重复层引用",
        RenderMeshLodValidationError::InvalidMetric => "LOD局部误差非有限或为负",
        RenderMeshLodValidationError::UnorderedMetric => "LOD局部误差逆序",
        RenderMeshLodValidationError::InvalidMesh => "LOD实际网格不合法",
        RenderMeshLodValidationError::MaterialLayoutMismatch => "LOD材质槽/默认材质不一致",
        RenderMeshLodValidationError::CapacityOverflow => "LOD几何容量算术溢出",
        RenderMeshLodValidationError::CapacityExceeded => "LOD几何容量超过实际Device或地址范围",
        RenderMeshLodValidationError::RevisionCollision => "同LOD链修订对应异内容",
        RenderMeshLodValidationError::InvalidRoute => "LOD实际来源/几何路由无效",
    };
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_lod_asset".into(),
        reason,
    }
}

#[cfg(test)]
mod tests;
