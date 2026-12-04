//! 同实际程序/family/Control身份选取与保活，资源布局仍来自原Main构造核。
use super::*;
impl AuthorPrograms {
    pub(in crate::canvas_wgpu::scene) fn resource_material_layout(
        &self,
        key: usize,
    ) -> Option<&wgpu::BindGroupLayout> {
        self.variants
            .values()
            .find(|f| f.resource_key & 143 == key & 143)
            .map(|f| &f.material_layout)
    }
    pub(in crate::canvas_wgpu::scene) fn material_layout(
        &self,
        key: usize,
        controlled: bool,
    ) -> Option<&wgpu::BindGroupLayout> {
        self.variants
            .iter()
            .find(|(k, f)| k.controlled == controlled && f.resource_key & 143 == key & 143)
            .map(|(_, f)| &f.material_layout)
    }
    pub(in crate::canvas_wgpu::scene) fn surface_for(
        &self,
        key: AuthorVariantKey,
    ) -> Option<&SurfacePipelines> {
        self.variants.get(&key).map(|f| &f.surface)
    }
    pub(in crate::canvas_wgpu::scene) fn transparent_for(
        &self,
        key: AuthorVariantKey,
    ) -> Option<&TransparentPipelines> {
        self.variants.get(&key).and_then(|f| f.transparent.as_ref())
    }
    pub(in crate::canvas_wgpu::scene) fn retain_for(
        &self,
        key: AuthorVariantKey,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) {
        if let Some(family) = self.variants.get(&key) {
            uploads.retain_author_program(family.owner.clone());
        }
    }
}
impl super::super::ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn control_material_layout(
        &self,
        key: usize,
    ) -> Option<&wgpu::BindGroupLayout> {
        self.author_programs.material_layout(key, true)
    }
}
