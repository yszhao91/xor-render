//! 不透明/Mask表面提交；冷目录只合并连续兼容状态，不改变透明或源对象身份。
use super::draw_count::DrawCountRoute;
use super::{draw_routes::SceneDrawRoutes, materials::MaterialGpuCache, SceneRenderer};
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::uploads::FrameUploads,
    canvas_wgpu::views::FrameView,
    production::{RenderAlphaMode, RenderWorkStats},
};

impl SceneRenderer {
    pub(super) fn draw_surfaces<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        routes: SceneDrawRoutes<'a>,
        view: &FrameView,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let cached = routes.runs(&self.mesh).map(|runs| {
            if style == CanvasDisplayStyle::Wireframe {
                &runs.wireframe_surface[..]
            } else {
                &runs.surface[..]
            }
        });
        let route = if style == CanvasDisplayStyle::Wireframe {
            DrawCountRoute::WireframeSurface
        } else {
            DrawCountRoute::Surface
        };
        let runs = cached
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(ordinal, run)| {
                (
                    run.base_batch as usize,
                    run.bins.clone(),
                    run.page,
                    Some((route, ordinal)),
                )
            });
        // 缓存存在时不构造逐bin迭代；稳态只访问实际run，不分配材质签名或目录。
        let single = cached
            .is_none()
            .then(|| 0..routes.count(&self.mesh))
            .into_iter()
            .flatten()
            .map(|bin| {
                (
                    routes.base_batch(&self.mesh, bin),
                    bin as u32..bin as u32 + 1,
                    routes.geometry(&self.mesh, bin).page,
                    None,
                )
            });
        let clipped = super::draw_routes::clip_runs(
            routes,
            &self.mesh,
            runs.chain(single),
            super::view_params::columns(view.raster_camera().view_projection()),
        );
        for (base, bins, page, cached_run) in clipped {
            let batch = &self.mesh.batches[base];
            let geometry = routes.geometry(&self.mesh, bins.start as usize);
            if (!routes.indirect() && batch.hlod_proxy)
                || !batch.draw_domain.visible_in(view.profile)
                || batch.material.surface.alpha_mode == RenderAlphaMode::Blend
                || (style == CanvasDisplayStyle::Wireframe && !batch.always_shaded)
                || (bins.end - bins.start == 1 && geometry.triangles.is_empty())
            {
                continue;
            }
            let raster = super::pipeline::raster::slot(
                batch.double_sided,
                self.skin_mirrored(base, batch.mirrored),
            );
            let surfaces = self.main_surface_for(
                &batch.material_key,
                view.profile,
                routes.indirect(),
                false,
                raster,
            );
            pass.set_pipeline(surfaces.get(
                batch.double_sided,
                self.skin_mirrored(base, batch.mirrored),
                self.environment.mode(),
            ));
            self.bind_main_material(
                pass,
                materials,
                uploads,
                &batch.material_key,
                batch.wind_recipe,
                view.output_slot,
                view.profile,
                false,
                (
                    raster,
                    if routes.indirect() {
                        super::material_programs::AuthorRasterRole::Visible
                    } else {
                        super::material_programs::AuthorRasterRole::Direct
                    },
                ),
            );
            self.geometry_pages.bind(page, pass, uploads);
            work.geometry_page_bind_calls += 1;
            if routes.indirect() {
                work += routes.draw_run(
                    pass,
                    view.output_slot as usize,
                    bins,
                    false,
                    cached_run,
                    uploads,
                );
            } else {
                pass.draw_indexed(geometry.triangles.clone(), 0, batch.instances.clone());
                work.indexed(
                    geometry.triangles.end - geometry.triangles.start,
                    batch.instances.end - batch.instances.start,
                    false,
                );
            }
            work.pipeline_bind_calls += 1;
            work.resource_bind_calls += 2 + u32::from(!self.mesh.wind_recipes.is_empty());
        }
        work
    }
}
