//! 原所有者的tile职责；复用同一模型和执行合同。
use super::*;

/// 瓦片状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileState {
    Unloaded,
    Loading,
    Loaded,
    Unloading,
}

/// 地形瓦片
#[derive(Debug, Clone)]
pub struct TerrainTile {
    pub(super) position: IVec2,
    pub(super) lod_level: u32,
    pub(super) heightmap: Vec<f32>,
    pub(super) state: TileState,
    #[allow(dead_code)]
    pub(super) size: usize,
}

impl TerrainTile {
    pub fn new(position: IVec2, lod_level: u32, size: usize) -> Self {
        Self {
            position,
            lod_level,
            heightmap: vec![0.0; size * size],
            state: TileState::Unloaded,
            size,
        }
    }

    pub fn position(&self) -> IVec2 {
        self.position
    }

    pub fn lod_level(&self) -> u32 {
        self.lod_level
    }

    pub fn state(&self) -> TileState {
        self.state
    }

    pub fn set_state(&mut self, state: TileState) {
        self.state = state;
    }

    pub fn heightmap(&self) -> &[f32] {
        &self.heightmap
    }

    pub fn heightmap_mut(&mut self) -> &mut [f32] {
        &mut self.heightmap
    }

    pub fn memory_size(&self) -> usize {
        self.heightmap.len() * std::mem::size_of::<f32>()
    }
}
