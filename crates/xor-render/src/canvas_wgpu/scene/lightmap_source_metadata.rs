//! 冷作者证明的静态成员目录借用原可见性额度；不创建另一份预算。
use super::SceneRenderer;
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceReservation};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn reserve_lightmap_source_metadata(
        &self,
        bytes: u64,
    ) -> Result<ResourceReservation, CanvasRenderError> {
        self.visibility_budget
            .reserve(bytes)
            .map_err(|error| CanvasRenderError::InvalidLightmap {
                reason: format!("静态光照来源目录准入失败（{bytes}B）：{error:?}"),
            })
    }
}
