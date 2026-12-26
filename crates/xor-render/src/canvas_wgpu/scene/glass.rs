//! 单层屏幕玻璃：冷目录与不可变opaque背景沿同一Scene权威计划。
pub(super) mod budget;
mod commit;
mod depth_reuse;
mod draw;
mod encoding;
mod execution;
mod graph;
mod metric;
#[cfg(test)]
mod observation;
mod owners;
mod plan;
mod programs;
#[cfg(test)]
mod tests;
use crate::production::{RenderMaterialSurface, RenderMaterialTextures};
pub(in crate::canvas_wgpu::scene) use metric::GlassDraw;
pub(in crate::canvas_wgpu::scene) use owners::GlassState;
pub(in crate::canvas_wgpu) use plan::GlassFramePlan;
pub(in crate::canvas_wgpu::scene) use programs::GlassBackgroundProgram;
/// 贴图B可能降低metallic；仅无贴图且factor1才能证明整面不透射。
pub(in crate::canvas_wgpu::scene) fn potentially_transmitting(
    surface: &RenderMaterialSurface,
    textures: &RenderMaterialTextures,
) -> bool {
    surface.transmission.is_some_and(|t| t.factor > 0.)
        && !(surface.metallic == 1. && textures.metallic_roughness.is_none())
}
