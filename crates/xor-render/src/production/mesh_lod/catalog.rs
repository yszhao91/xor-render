//! 完整快照的冷解析；同物理像素/几何 Arc 只克隆所有权，不复制顶点。
use std::collections::HashMap;

use super::{MeshLodFallback, RenderMeshLodChain, RenderMeshLodValidationError as Error};
use crate::production::RenderMeshAsset;

pub struct MeshLodAssetCatalog<'a> {
    meshes: HashMap<&'a str, &'a RenderMeshAsset>,
    chains: HashMap<&'a str, &'a RenderMeshLodChain>,
}

/// 纯 CPU 计划私有拥有一份冻结的解析结果；首项永远是原网格。
/// 公共 MeshAsset 可变，不能把此结果跨权威资产修订当作新的可信输入。
#[derive(Clone)]
pub struct ResolvedMeshLodChain {
    pub(crate) meshes: Vec<RenderMeshAsset>,
    pub(crate) geometric_errors: Vec<f32>,
    pub(crate) local_minimum: [f32; 3],
    pub(crate) local_maximum: [f32; 3],
    pub(crate) fallback: Option<MeshLodFallback>,
}

impl ResolvedMeshLodChain {
    pub fn meshes(&self) -> &[RenderMeshAsset] {
        &self.meshes
    }
    pub fn geometric_errors(&self) -> &[f32] {
        &self.geometric_errors
    }
    pub fn local_bounds(&self) -> [[f32; 3]; 2] {
        [self.local_minimum, self.local_maximum]
    }
    pub fn fallback(&self) -> Option<MeshLodFallback> {
        self.fallback
    }
}

impl<'a> MeshLodAssetCatalog<'a> {
    /// 不采用 HashMap 最后覆盖；歧义目录在任何 GPU/权威缓存提交前拒绝。
    pub fn new(
        meshes: &'a [RenderMeshAsset],
        chains: &'a [RenderMeshLodChain],
    ) -> Result<Self, Error> {
        let mut result = Self {
            meshes: HashMap::new(),
            chains: HashMap::new(),
        };
        for mesh in meshes {
            if mesh.key.trim().is_empty() {
                return Err(Error::EmptyKey);
            }
            if result.meshes.insert(&mesh.key, mesh).is_some() {
                return Err(Error::DuplicateMeshKey);
            }
        }
        for chain in chains {
            chain.validate()?;
            if result.chains.insert(&chain.base_mesh_key, chain).is_some() {
                return Err(Error::DuplicateBaseChain);
            }
        }
        Ok(result)
    }

    /// 原网格缺失时交由现有 primitive fallback；不能从孤立粗层替代原网格。
    pub fn resolve(&self, base_key: &str) -> Result<Option<ResolvedMeshLodChain>, Error> {
        let Some(base) = self.meshes.get(base_key).copied() else {
            return Ok(None);
        };
        base.validate().map_err(|_| Error::InvalidMesh)?;
        let Some(chain) = self.chains.get(base_key).copied() else {
            return Ok(Some(ResolvedMeshLodChain::base(
                base,
                MeshLodFallback::MissingChain,
            )));
        };
        if base.revision != chain.base_revision {
            return Ok(Some(ResolvedMeshLodChain::base(
                base,
                MeshLodFallback::RevisionMismatch,
            )));
        }
        let mut meshes = vec![base.clone()];
        let mut errors = vec![0.0];
        for level in &chain.levels {
            let Some(mesh) = self.meshes.get(level.mesh_key.as_str()).copied() else {
                return Ok(Some(ResolvedMeshLodChain::base(
                    base,
                    MeshLodFallback::MissingMesh,
                )));
            };
            if mesh.revision != level.revision {
                return Ok(Some(ResolvedMeshLodChain::base(
                    base,
                    MeshLodFallback::RevisionMismatch,
                )));
            }
            mesh.validate().map_err(|_| Error::InvalidMesh)?;
            super::validation::material_layout(base, mesh)?;
            meshes.push(mesh.clone());
            errors.push(level.geometric_error_local);
        }
        Ok(Some(ResolvedMeshLodChain::new(meshes, errors, None)))
    }
}
