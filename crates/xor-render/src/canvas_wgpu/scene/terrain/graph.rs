//! 来源实际计划/当前票据；mapped目录和scratch在同原LOD owner中保活。
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{TerrainGraphBuffer, TerrainGraphLayout},
};
use std::sync::Arc;
fn layout(
    leases: &[ResourceLease; 3],
    level: u32,
    mask: u32,
) -> Result<Arc<TerrainGraphLayout>, CanvasRenderError> {
    TerrainGraphLayout::new(
        leases.each_ref().map(|l| TerrainGraphBuffer {
            allocation_id: l.id(),
            logical_bytes: l.bytes(),
        }),
        level,
        mask,
    )
    .map(Arc::new)
    .map_err(|_| super::layout::invalid())
}
impl super::TerrainResourcePlan {
    pub(in crate::canvas_wgpu::scene) fn graph_layout(
        &self,
        mask: u32,
    ) -> Result<Arc<TerrainGraphLayout>, CanvasRenderError> {
        layout(&self.leases, self.maximum_level, mask)
    }
}
impl super::TerrainVisibility {
    pub(in crate::canvas_wgpu::scene) fn graph_layout(
        &self,
        mask: u32,
    ) -> Result<Arc<TerrainGraphLayout>, CanvasRenderError> {
        layout(&self.leases, self.maximum_level, mask)
    }
}
