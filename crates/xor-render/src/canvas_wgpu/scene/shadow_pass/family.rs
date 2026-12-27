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
        let family = ShadowFamilyRef {
            family_slot: slot,
            ..family
        };
        let mut total = RenderWorkStats::default();
        for layer in family.layers() {
            let matrix = self
                .shadow_geometry
                .caster_routes()
                .find(|r| r.key == layer.key())
                .map(|r| r.light_view_projection);
            total += self.draw_shadow_slice(encoder, uploads, family, &layer, matrix, None);
        }
        total
    }

    pub(in crate::canvas_wgpu::scene) fn draw_shadow(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: &[LayerWork],
    ) -> RenderWorkStats {
        let mut total = RenderWorkStats::default();
        let mut work = plan.iter();
        for (slot, family) in self.shadow_families.families().enumerate() {
            let family = ShadowFamilyRef {
                family_slot: slot as u32,
                ..family
            };
            for layer in family.layers() {
                let job = work.next().expect("每层都有同帧更新计划");
                assert_eq!(job.key, layer.key());
                match job.clips {
                    None => {
                        total += self
                            .draw_shadow_slice(encoder, uploads, family, &layer, job.matrix, None)
                    }
                    Some(clips) => {
                        for rect in clips.into_iter().flatten() {
                            total += self.draw_shadow_slice(
                                encoder,
                                uploads,
                                family,
                                &layer,
                                job.matrix,
                                Some(rect),
                            );
                        }
                    }
                }
            }
        }
        assert!(work.next().is_none());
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
    Some(stats.shadow_scope(
        key.family_slot,
        key.cascade_index,
        [r.x, r.y, r.width, r.height],
    ))
}
