//! 规范手工地表控制源；三层预乘权重与覆盖率共用一个不可变数据所有者。
mod brush;
mod codec;
mod importer;
mod limits;
mod payload;
mod sampling;
pub use brush::{
    brush_control, TerrainControlBrushMode, TerrainControlBrushRecipe, TerrainControlBrushResult,
};
pub use codec::{
    decode_terrain_control_payload, encode_terrain_control_payload,
    encoded_terrain_control_payload_byte_len, probe_terrain_control_payload, TerrainControlProbe,
};
pub use importer::TerrainControlCookImporter;
pub use limits::TerrainControlLimits;
pub use payload::{TerrainControlPayload, TERRAIN_CONTROL_VERSION};
pub use sampling::{sample_control, TerrainControlSample};
#[cfg(test)]
mod tests;
