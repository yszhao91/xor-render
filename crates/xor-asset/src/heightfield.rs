//! 唯一受限FLOAT32高度源；GPU分块与作者Actor均借这份不可变载荷。
mod brush;
mod codec;
mod earthwork;
mod erosion;
mod importer;
mod material_frame;
mod noise;
mod payload;
mod r16;
mod site;
mod surface;
pub use brush::{HeightfieldBrushMode, HeightfieldBrushRecipe, HeightfieldBrushResult};
pub use codec::{
    decode_heightfield_payload, encode_heightfield_payload, encoded_heightfield_payload_byte_len,
    probe_heightfield_payload, HeightfieldProbe,
};
pub use earthwork::HeightfieldEarthwork;
pub use erosion::{
    erode_heightfield, HeightfieldErosionLimits, HeightfieldErosionPlan,
    HeightfieldErosionProgress, HeightfieldErosionRecipe, HeightfieldErosionResult,
    HeightfieldErosionStatistics, HeightfieldHydraulicErosion, HeightfieldThermalErosion,
};
pub use importer::HeightfieldCookImporter;
pub use material_frame::{
    generated_heightfield_grid_vertex, HeightfieldGridVertex, HeightfieldMaterialFrameSample,
};
pub use noise::{HeightfieldLandforms, HeightfieldNoiseRecipe, HeightfieldValley};
pub use payload::{HeightfieldLimits, HeightfieldPayload};
pub use site::HeightfieldSiteProfile;
pub use surface::HeightfieldSurfaceSample;
#[cfg(test)]
mod tests;
