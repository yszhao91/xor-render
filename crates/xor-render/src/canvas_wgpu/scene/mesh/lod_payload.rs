//! SceneMesh 持有 Light 的实际 source/error/bin 输入，不复制持久对象表。
use super::{GeometryPageExtent, LogicalLodGeometry};
use crate::canvas_wgpu::scene::visibility::lod::{
    LodBinInput, LodCatalogInput, LodError, LodSource,
};

#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct SceneLodPayload {
    pub(in crate::canvas_wgpu::scene) terrain_choices: Vec<[u32; 8]>,
    pub(in crate::canvas_wgpu::scene) sources: Vec<LodSource>,
    pub(in crate::canvas_wgpu::scene) errors: Vec<LodError>,
    pub(in crate::canvas_wgpu::scene) geometry: Vec<LogicalLodGeometry>,
    pub(in crate::canvas_wgpu::scene) bins: Vec<LodBinInput>,
}

impl SceneLodPayload {
    pub(in crate::canvas_wgpu::scene) fn input<'a>(
        &'a self,
        pages: &'a [GeometryPageExtent],
    ) -> LodCatalogInput<'a> {
        LodCatalogInput {
            terrain_choices: &self.terrain_choices,
            sources: &self.sources,
            errors: &self.errors,
            bins: &self.bins,
            pages,
        }
    }
}
