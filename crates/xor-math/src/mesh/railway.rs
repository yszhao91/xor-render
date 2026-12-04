//! 按固定世界距离生成确定性铁路分块网格。
mod generate;
mod geometry;
mod types;

#[cfg(test)]
mod tests;

pub use generate::generate_railway_track;
pub use types::{
    RailwayTrackChunk, RailwayTrackError, RailwayTrackLimits, RailwayTrackMesh, RailwayTrackOptions,
};
