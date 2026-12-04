//! 层view只能由真实family owner借出，全部层共享同一Texture收费凭证。
use super::ShadowFamilyRef;
use crate::canvas_wgpu::{scene::shadow_cascades::ShadowSliceKey, uploads::FrameUploads};

pub(in crate::canvas_wgpu::scene) struct ShadowLayerRef<'a> {
    family: ShadowFamilyRef<'a>,
    index: u32,
}
impl<'a> ShadowFamilyRef<'a> {
    pub(in crate::canvas_wgpu::scene) fn layers(self) -> impl Iterator<Item = ShadowLayerRef<'a>> {
        (0..self.cascade_count).map(move |index| ShadowLayerRef {
            family: self,
            index,
        })
    }
}
impl ShadowLayerRef<'_> {
    pub(in crate::canvas_wgpu::scene) fn key(&self) -> ShadowSliceKey {
        ShadowSliceKey {
            family_slot: self.family.family_slot,
            cascade_index: self.index,
        }
    }
    pub(in crate::canvas_wgpu::scene) fn view(&self) -> &wgpu::TextureView {
        if self.family.cascade_count == 1 {
            self.family.view
        } else {
            &self.family.layer_views[self.index as usize]
        }
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn lease(
        &self,
    ) -> &crate::canvas_wgpu::resource_budget::ResourceLease {
        self.family.lease
    }
    pub(in crate::canvas_wgpu::scene) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        self.family.retain(uploads);
    }
}
