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
            // 只有已提交的同一层且仅风姿态变化时才能跳过未覆盖区域。否则仍执行完整清除。
            if index < 32
                && reuse.wind_only & (1 << index) != 0
                && self
                    .pipelines
                    .split
                    .as_ref()
                    .is_some_and(|p| p.covered || p.final_receiver)
            {
                if let Some(clips) = matrix.and_then(|m| {
                    region::wind_regions(&self.mesh, m, family.resolution, reuse.changed_recipes)
                }) {
                    for rect in clips.into_iter().flatten() {
                        total += self.draw_shadow_slice(
                            encoder,
                            uploads,
                            family,
                            &layer,
                            matrix,
                            Some(rect),
                        );
                    }
                    continue;
                }
                total += self.draw_shadow_slice(encoder, uploads, family, &layer, matrix, None);
                continue;
            }
            let clip = matrix.and_then(|m| {
                (index < 32 && reuse.wind_only & (1 << index) != 0)
                    .then(|| region::wind_rect(&self.mesh, m, family.resolution))
                    .flatten()
            });
            total += self.draw_shadow_slice(encoder, uploads, family, &layer, matrix, clip);
        }
        total
    }
}

/// 多个半开裁剪矩形分别记录。无绘制层没有样本，不能补成整层更新。
#[cfg(debug_assertions)]
pub(super) fn study(
    scene: &SceneRenderer,
    uploads: &FrameUploads<'_>,
    size: u32,
    layer: &ShadowLayerRef<'_>,
    clip: Option<region::Rect>,
) -> Option<super::super::gpu_timing::raster::RasterStudy> {
    let completed = scene.diagnostics.frame_index;
    let stats = super::super::gpu_timing::raster::RasterStudy::new(
        uploads,
        completed,
        "DirectionalShadow",
    )?;
    let frame = completed + 1;
    let key = layer.key();
    let r = clip.unwrap_or(region::Rect {
        x: 0,
        y: 0,
        width: size,
        height: size,
    });
    eprintln!(
        "[ShadowSlice] frame={frame} family={} layer={} size={size} rect={},{},{},{}",
        key.family_slot, key.cascade_index, r.x, r.y, r.width, r.height
    );
    Some(stats)
}
