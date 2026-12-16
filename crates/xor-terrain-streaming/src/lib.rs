use rcmg_game::{IVec2, Vec3};
use std::collections::{HashMap, VecDeque};

#[cfg(test)]
mod tests;

#[path = "tile.rs"]
mod tile;
pub use tile::TerrainTile;
pub use tile::TileState;
#[path = "streaming.rs"]
mod streaming;
pub use streaming::TerrainStreaming;

/// 显式 3D Tiles 1.1 元数据准入，不读取或解码内容资源。
pub mod tileset;
