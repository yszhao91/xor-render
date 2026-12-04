//! 各向异性及Sheen共享三槽冷身份；标量仍在唯一176B表，不拆Storage批。
pub(in crate::canvas_wgpu::scene::materials) mod bindings;
mod deferred;
mod key;
mod plan;
mod sampling;
pub(super) mod validation;
use super::MaterialBindingKey;
pub(super) use key::SurfaceLayerKey;
pub(super) use plan::LayerBindingPlan;
pub(super) use sampling::{LayerSamplingKey, LayerSamplingOwner};
impl MaterialBindingKey {
    pub(in crate::canvas_wgpu::scene) fn surface_layers(&self) -> bool {
        self.layers_active
    }
    pub(in crate::canvas_wgpu::scene) fn has_sheen(&self) -> bool {
        self.layers_sheen
    }
    /// Storage合批允许参数不同，资源需求由批成员的来源存在性OR维护。
    pub(in crate::canvas_wgpu::scene) fn with_surface_layers(
        mut self,
        active: bool,
        sheen: bool,
    ) -> Self {
        self.layers_active = active || self.program_texture_mask() & (7 << 12) != 0;
        self.layers_sheen = sheen;
        self
    }
}

#[cfg(test)]
mod test_access;
