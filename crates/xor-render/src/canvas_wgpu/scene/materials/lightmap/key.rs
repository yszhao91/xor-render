//! 相同作者材质但不同atlas/真实HDR来源不得共享错误的GPU参数或BG。
use crate::{canvas_scene::CanvasLightmapBinding, production::RenderLightmapAsset};
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) struct LightmapBindingKey {
    pub key: String,
    pub revision: u64,
    pub content_id: [u8; 32],
    pub atlas: [u32; 4],
}
impl LightmapBindingKey {
    pub(super) fn new(binding: &CanvasLightmapBinding, asset: &RenderLightmapAsset) -> Self {
        Self {
            key: asset.key().into(),
            revision: asset.revision(),
            content_id: asset.content_id(),
            atlas: [
                binding.uv_scale[0],
                binding.uv_scale[1],
                binding.uv_offset[0],
                binding.uv_offset[1],
            ]
            .map(f32::to_bits),
        }
    }
    pub(in crate::canvas_wgpu::scene) fn apply(
        &self,
        value: &mut super::super::MaterialParameters,
    ) {
        value.optics[3] = 1.0;
        value.lightmap_atlas = self.atlas.map(f32::from_bits);
    }
    /// Storage的atlas属于逐实例参数行；资源批键仅区分真实bank，Attributes仍由BG固定行。
    pub(in crate::canvas_wgpu::scene) fn resource_key(&self, storage: bool) -> Self {
        let mut value = self.clone();
        if storage {
            value.atlas = [1.0, 1.0, 0.0, 0.0].map(f32::to_bits);
        }
        value
    }
}
impl super::super::MaterialBindingKey {
    pub(in crate::canvas_wgpu::scene) fn lightmap(&self) -> Option<&LightmapBindingKey> {
        self.lightmap.as_ref()
    }
    pub(in crate::canvas_wgpu::scene) fn with_lightmap(
        mut self,
        value: Option<LightmapBindingKey>,
    ) -> Self {
        if let (Some(parameters), Some(lm)) = (&mut self.parameters, &value) {
            parameters[27] = 1.0f32.to_bits();
            parameters[44..48].copy_from_slice(&lm.atlas);
        }
        self.lightmap = value;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn apply_lightmap(
        &self,
        value: &mut super::super::MaterialParameters,
    ) {
        if let Some(lm) = &self.lightmap {
            lm.apply(value);
        }
    }
}
