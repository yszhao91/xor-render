//! 不透明深度之后的标准覆盖透明队列；不以alpha覆盖冒充折射/吸收或OIT。
use super::{materials::MaterialGpuCache, mesh::transparent::TransparentDraw, SceneRenderer};
use crate::{
    canvas::RenderCanvasProfile, canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::uploads::FrameUploads, production::RenderWorkStats,
};

impl SceneRenderer {
    #[expect(
        clippy::too_many_arguments,
        reason = "透明队列独立借用实际 Pass、材质和上传所有者及逐 view 策略"
    )]
    pub(super) fn draw_transparent<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        draws: &[TransparentDraw],
        style: CanvasDisplayStyle,
        profile: RenderCanvasProfile,
        slot: u32,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        for draw in draws {
            let batch = &self.mesh.batches[draw.batch];
            if !batch.draw_domain.visible_in(profile)
                || (style == CanvasDisplayStyle::Wireframe && !batch.always_shaded)
            {
                continue;
            }
            let raster = super::pipeline::raster::slot(
                batch.double_sided,
                self.skin_mirrored(draw.batch, batch.mirrored),
            );
            pass.set_pipeline(
                self.main_transparent_for(&batch.material_key, profile, false, raster)
                    .get(
                        batch.double_sided,
                        self.skin_mirrored(draw.batch, batch.mirrored),
                        self.environment.mode(),
                    ),
            );
            self.bind_main_material(
                pass,
                materials,
                uploads,
                &batch.material_key,
                batch.wind_recipe,
                slot,
                profile,
                false,
                (
                    raster,
                    super::material_programs::AuthorRasterRole::Transparent,
                ),
            );
            // 来源实例为外层，全部物理片段为内层，保持透明覆盖顺序及原身份。
            for bin in self.mesh.base_fragments[draw.batch].clone() {
                let geometry = &self.mesh.base_bins[bin as usize].geometry;
                if geometry.triangles.is_empty() {
                    continue;
                }
                self.geometry_pages.bind(geometry.page, pass, uploads);
                pass.draw_indexed(
                    geometry.triangles.clone(),
                    0,
                    draw.instance..draw.instance + 1,
                );
                work.geometry_page_bind_calls += 1;
                work.indexed(geometry.triangles.end - geometry.triangles.start, 1, false);
            }
            work.pipeline_bind_calls += 1;
            work.resource_bind_calls += 2 + u32::from(!self.mesh.wind_recipes.is_empty());
        }
        work
    }
}
