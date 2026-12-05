use super::super::{
    RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits,
    RenderAssetPackageStats as Stats,
    error::{add, limit},
    io::Writer,
};
use super::{BlobKind, BlobRecord};
use crate::production::{RenderAssetSnapshot, RenderMeshVertex};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc};

#[path = "source/encoding.rs"]
mod encoding;
#[path = "source/environments.rs"]
mod environments;
#[path = "source/heightfield_encoding.rs"]
mod heightfield_encoding;
#[path = "source/insertion.rs"]
mod insertion;
#[path = "source/lightmaps.rs"]
mod lightmaps;
#[path = "source/terrain.rs"]
mod terrain;
#[path = "source/terrain_control.rs"]
mod terrain_control;
enum Source<'a> {
    TerrainControl(&'a Arc<xor_asset::TerrainControlPayload>),
    Heightfield(&'a Arc<xor_asset::HeightfieldPayload>),
    Vertex(&'a Arc<[RenderMeshVertex]>),
    Index(&'a Arc<[u32]>),
    Bytes(&'a Arc<[u8]>),
    Uv1(&'a Arc<[[f32; 2]]>),
    NormalMoments(&'a Arc<xor_asset::NormalMomentChain>),
    Environment(&'a crate::production::RenderEnvironmentAsset),
    Lightmap(&'a crate::production::RenderLightmapAsset),
    Animation(&'a Arc<crate::production::RenderMeshAnimation>),
}
pub(in crate::production::asset_package) struct SourceBanks<'a> {
    sources: Vec<Source<'a>>,
    limits: Limits,
    ids: HashMap<(u8, usize, usize), u32>,
    chain_ids: HashMap<usize, u32>,
}
fn identity<T>(kind: BlobKind, value: &Arc<[T]>) -> (u8, usize, usize) {
    (
        kind as u8,
        Arc::as_ptr(value).cast::<T>() as usize,
        value.len(),
    )
}
impl<'a> SourceBanks<'a> {
    pub fn collect(
        assets: &'a RenderAssetSnapshot,
        limits: Limits,
        stats: &mut Stats,
    ) -> Result<Self, Error> {
        let mut result = Self {
            sources: Vec::new(),
            limits,
            ids: HashMap::new(),
            chain_ids: HashMap::new(),
        };
        for mesh in &assets.meshes {
            if let Some(animation) = &mesh.animation {
                result.insert(
                    (
                        BlobKind::Animation as u8,
                        Arc::as_ptr(animation) as usize,
                        0,
                    ),
                    Source::Animation(animation),
                    limits,
                    stats,
                )?;
            }
            result.insert(
                identity(BlobKind::Vertex, &mesh.vertices),
                Source::Vertex(&mesh.vertices),
                limits,
                stats,
            )?;
            result.insert(
                identity(BlobKind::Index, &mesh.indices),
                Source::Index(&mesh.indices),
                limits,
                stats,
            )?;
            if let Some(uv) = &mesh.uv1 {
                result.insert(identity(BlobKind::Uv1, uv), Source::Uv1(uv), limits, stats)?;
            }
            for submesh in &mesh.submeshes {
                if let Some(edges) = &submesh.edge_indices {
                    result.insert(
                        identity(BlobKind::Index, edges),
                        Source::Index(edges),
                        limits,
                        stats,
                    )?;
                }
            }
        }
        for texture in &assets.textures {
            for mip in &texture.mips {
                result.insert(
                    identity(BlobKind::Bytes, &mip.rgba8),
                    Source::Bytes(&mip.rgba8),
                    limits,
                    stats,
                )?;
            }
            if let Some(chain) = &texture.cooked_bc7 {
                let key = Arc::as_ptr(chain) as usize;
                let next_id = result.chain_ids.len() as u32;
                result
                    .chain_ids
                    .try_reserve(1)
                    .map_err(|_| Error::AllocationFailed)?;
                result.chain_ids.entry(key).or_insert(next_id);
                for mip in &chain.mips {
                    result.insert(
                        identity(BlobKind::Bytes, &mip.blocks),
                        Source::Bytes(&mip.blocks),
                        limits,
                        stats,
                    )?;
                }
            }
        }
        for pair in &assets.normal_statistics {
            result.insert(
                moment_identity(&pair.chain),
                Source::NormalMoments(&pair.chain),
                limits,
                stats,
            )?;
        }
        result.collect_environments(assets, limits, stats)?;
        result.collect_lightmaps(assets, limits, stats)?;
        result.collect_terrain(assets, limits, stats)?;
        result.collect_terrain_controls(assets, limits, stats)?;
        Ok(result)
    }
    fn lookup(&self, key: (u8, usize, usize)) -> Result<u32, Error> {
        self.ids
            .get(&key)
            .copied()
            .ok_or_else(|| Error::invalid("bank", "", "载荷未纳入冷目录"))
    }
    pub fn normal_moments(&self, value: &Arc<xor_asset::NormalMomentChain>) -> Result<u32, Error> {
        self.lookup(moment_identity(value))
    }
    pub fn animation(
        &self,
        value: &Arc<crate::production::RenderMeshAnimation>,
    ) -> Result<u32, Error> {
        self.lookup((BlobKind::Animation as u8, Arc::as_ptr(value) as usize, 0))
    }
    pub fn vertex(&self, value: &Arc<[RenderMeshVertex]>) -> Result<u32, Error> {
        self.lookup(identity(BlobKind::Vertex, value))
    }
    pub fn index(&self, value: &Arc<[u32]>) -> Result<u32, Error> {
        self.lookup(identity(BlobKind::Index, value))
    }
    pub fn uv1(&self, value: &Arc<[[f32; 2]]>) -> Result<u32, Error> {
        self.lookup(identity(BlobKind::Uv1, value))
    }
    pub fn bytes(&self, value: &Arc<[u8]>) -> Result<u32, Error> {
        self.lookup(identity(BlobKind::Bytes, value))
    }
    /// 只写共享owner的首遇编号，不写地址，也不按内容合并不同owner。
    pub fn chain(&self, value: &Arc<xor_asset::CookedBc7Chain>) -> Result<u32, Error> {
        self.chain_ids
            .get(&(Arc::as_ptr(value) as usize))
            .copied()
            .ok_or_else(|| Error::invalid("BC7", "", "派生owner未纳入冷目录"))
    }
}
fn moment_identity(value: &Arc<xor_asset::NormalMomentChain>) -> (u8, usize, usize) {
    (
        BlobKind::NormalMoments as u8,
        Arc::as_ptr(value) as usize,
        value.mips.len(),
    )
}
