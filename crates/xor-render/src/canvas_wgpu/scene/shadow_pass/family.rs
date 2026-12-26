//! 阴影族逐层比对已提交的签名，只将可证明安全的风动区域送去局部刷新。
use super::*;
impl SceneRenderer {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn draw_shadow_family(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        family: ShadowFamilyRef<'_>,
    ) -> RenderWorkStats {
        let slot = self
            .shadow_families
            .families()
            .position(|f| f.lease.same_allocation(family.lease))
            .unwrap_or(0) as u32;
        self.draw_shadow_family_at(encoder, uploads, family, slot, None, Default::default())
    }

    pub(super) fn draw_shadow_family_at(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        family: ShadowFamilyRef<'_>,
        slot: u32,
        projection: Option<[[f32; 4]; 4]>,
        reuse: super::super::shadow_cache::LayerReuse,
    ) -> RenderWorkStats {
        let family = ShadowFamilyRef {
            family_slot: slot,
            ..family
        };
        let mut total = RenderWorkStats::default();
        for (index, layer) in family.layers().enumerate() {
            if index < 32 && reuse.unchanged & (1 << index) != 0 {
                continue;
            }
            let matrix = if self.config.uses_shadow_cascades() {
                self.shadow_geometry
                    .caster_routes()
                    .find(|r| r.key == layer.key())
                    .map(|r| r.light_view_projection)
            } else {
                projection
            };
            let clip = matrix.and_then(|m| {
                (index < 32 && reuse.wind_only & (1 << index) != 0)
                    .then(|| region::wind_rect(&self.mesh, m, family.resolution))
                    .flatten()
            });
            total += self.draw_shadow_slice(encoder, uploads, family, layer, matrix, clip);
        }
        total
    }
}
