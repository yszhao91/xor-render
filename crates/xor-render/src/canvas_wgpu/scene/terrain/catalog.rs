//! 原Actor/patch在flatten后映到实际logical draw；邻接不拿visible槽作身份。
use crate::canvas_wgpu::CanvasRenderError;
use std::{collections::HashMap, sync::Arc};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::canvas_wgpu::scene) struct TerrainPatchGpu {
    pub source: [u32; 4],
    pub neighbors: [u32; 4],
    pub ranges: [u32; 4],
    pub policy: [f32; 4],
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct TerrainCatalog {
    pub rows: Arc<[TerrainPatchGpu]>,
    pub maximum_level: u32,
}
struct TerrainPending {
    owner: String,
    patch: u32,
    row: TerrainPatchGpu,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct TerrainCatalogBuilder {
    pending: Vec<TerrainPending>,
}
impl TerrainCatalogBuilder {
    pub(in crate::canvas_wgpu::scene) fn push(
        &mut self,
        owner: &str,
        patch: usize,
        source: u32,
        pair: &crate::production::RenderTerrainGridAsset,
        error_first: u32,
    ) -> Result<(), CanvasRenderError> {
        let p = &pair.patches()[patch];
        let count = u32::try_from(pair.patches().len()).map_err(|_| invalid())?;
        self.pending.try_reserve(1).map_err(|_| invalid())?;
        self.pending.push(TerrainPending {
            owner: owner.into(),
            patch: patch as u32,
            row: TerrainPatchGpu {
                source: [source, 0, count, pair.settings().maximum_level()],
                neighbors: p.neighbors,
                ranges: [0, p.choices.len() as u32, error_first, 0],
                policy: [p.minimum[1], p.maximum[1], pair.settings().pixel_error, 0.0],
            },
        });
        Ok(())
    }
    pub(in crate::canvas_wgpu::scene) fn finish(
        self,
        limit: u64,
    ) -> Result<TerrainCatalog, CanvasRenderError> {
        if self.pending.is_empty() {
            return Ok(TerrainCatalog::default());
        }
        let bytes = self.pending.len() as u64
            * (std::mem::size_of::<TerrainPending>() as u64
                + 2 * std::mem::size_of::<TerrainPatchGpu>() as u64);
        if bytes > limit {
            return Err(invalid());
        }
        let mut positions = HashMap::new();
        positions
            .try_reserve(self.pending.len())
            .map_err(|_| invalid())?;
        let owner_bytes = self
            .pending
            .iter()
            .try_fold(0u64, |n, p| n.checked_add(p.owner.capacity() as u64))
            .ok_or_else(invalid)?;
        if bytes
            .checked_add(owner_bytes)
            .and_then(|n| n.checked_add(positions.capacity() as u64 * 32))
            .is_none_or(|n| n > limit)
        {
            return Err(invalid());
        }
        for (i, p) in self.pending.iter().enumerate() {
            positions.insert((p.owner.as_str(), p.patch), i as u32);
        }
        if positions.len() != self.pending.len() {
            return Err(invalid());
        }
        let mut rows = Vec::new();
        rows.try_reserve_exact(self.pending.len())
            .map_err(|_| invalid())?;
        for p in &self.pending {
            let mut row = p.row;
            row.source[1] = *positions.get(&(p.owner.as_str(), 0)).ok_or_else(invalid)?;
            for n in &mut row.neighbors {
                if *n != u32::MAX {
                    *n = *positions.get(&(p.owner.as_str(), *n)).ok_or_else(invalid)?;
                }
            }
            rows.push(row);
        }
        Ok(TerrainCatalog {
            maximum_level: rows.iter().map(|r| r.source[3]).max().unwrap(),
            rows: rows.into(),
        })
    }
}
fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_terrain_catalog".into(),
        reason: "地形patch/source/邻接目录或冷额度不一致",
    }
}
