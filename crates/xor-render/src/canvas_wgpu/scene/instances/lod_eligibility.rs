//! 实际多层且内联Opaque/Mask来源的unlit变更须重装描述；交互标记由GPU即时强制base。
use super::{mirrored_scale, CanvasMaterialBinding, CanvasSceneObject, InstanceRecord};

impl InstanceRecord {
    pub(super) fn lod_eligibility_matches(&self, object: &CanvasSceneObject) -> bool {
        !self.lod_eligibility_tracked
            || self.material.inline_surface.unlit == object.material.inline_surface.unlit
    }
}

pub(super) fn object_alpha_can_lod(material: &CanvasMaterialBinding) -> bool {
    matches!(
        material.inline_surface.alpha_mode,
        crate::production::RenderAlphaMode::Opaque | crate::production::RenderAlphaMode::Mask
    )
}

impl InstanceRecord {
    pub(super) fn compatible(&self, object: &CanvasSceneObject, numeric_material: bool) -> bool {
        (!self.native_inline || super::super::native_lines::validate_material(&object.material.inline_surface,&object.material.inline_textures,object.material.inline_graph.is_some()).is_ok())
            && self.interaction_role == object.interaction_role
            && self.shape == object.shape
            && self.mesh_asset == object.mesh_asset
            && self.lightmap == object.lightmap
            && self.wind == object.wind
            && (self.material == object.material
                || (numeric_material
                    && self.material.use_inline == object.material.use_inline
                    // 开关也影响引用材质，不能由只更新内联行的数值增量吞掉。
                    && self.material.thin_diffuse_from_alpha == object.material.thin_diffuse_from_alpha
                    && self.material.slots == object.material.slots
                    // 改图会改变原共享程序目录，不能由标量Delta吞掉。
                    && self.material.inline_graph == object.material.inline_graph
                    && self.material.inline_surface.clearcoat.map(|c| c.factor > 0.0) == object.material.inline_surface.clearcoat.map(|c| c.factor > 0.0)
                    && super::super::glass::potentially_transmitting(&self.material.inline_surface,&self.material.inline_textures) == super::super::glass::potentially_transmitting(&object.material.inline_surface,&object.material.inline_textures)
                    && self.material.inline_surface.volume.is_some_and(|v|v.thickness>0.) == object.material.inline_surface.volume.is_some_and(|v|v.thickness>0.)
                    && self.material.inline_textures == object.material.inline_textures
                    && self.material.inline_surface.anisotropy.is_some() == object.material.inline_surface.anisotropy.is_some()
                    && self.material.inline_surface.sheen.is_some() == object.material.inline_surface.sheen.is_some()
                    && self.material.inline_surface.declares_specular_extension() == object.material.inline_surface.declares_specular_extension()
                    && self.material.inline_surface.double_sided
                        == object.material.inline_surface.double_sided
                    && self.material.inline_surface.alpha_mode
                        == object.material.inline_surface.alpha_mode))
            && self.visible == object.visible
            && self.renderable == object.renderable
            && self.casts_shadow == object.cast_shadows
            && self.state.shadow_caster_policy.keeps_geometry(
                self.visible,
                self.renderable,
                self.casts_shadow,
            ) == object.keeps_render_geometry()
            && self.lod_eligibility_matches(object)
            // 没有表面槽的隐藏/工具来源不影响光栅批目录。
            && (self.slots.is_empty()
                || mirrored_scale(self.state.scale) == mirrored_scale(object.scale))
    }
}

#[cfg(test)]
mod tests;
