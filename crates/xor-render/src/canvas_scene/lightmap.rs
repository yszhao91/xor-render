//! 静态GI作者绑定与实际接收资格；不生成/刷新假烘焙结果。
#[path = "lightmap/capture.rs"]
mod capture;
mod qualification;
mod static_lighting;
mod types;
pub use capture::{capture_lightmap_bake_source, LightmapBakeSourceCapture};
pub use qualification::qualify_lightmap_receiver;
pub use types::{CanvasLightmapBinding, CanvasLightmapError, CanvasLightmapState};
#[cfg(test)]
#[path = "lightmap/tests.rs"]
mod tests;
