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

/// 与文件格式、图形后端无关的层次地形选择与驻留切换。
pub mod hierarchy;
/// 显式 3D Tiles 1.1 元数据准入，不读取或解码内容资源。
pub mod tileset;
