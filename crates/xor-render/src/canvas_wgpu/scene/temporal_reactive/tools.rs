//! Overlay三角仍沿真实主图筛选目录；不能Direct重放被GPU筛掉的工具。
use super::super::{
    SceneRenderer, draw_count::DrawCountRoute, materials::MaterialGpuCache, mesh::SceneDrawDomain,
};
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{uploads::FrameUploads, views::FrameView},
    production::{RenderAlphaMode, RenderWorkStats},
};

impl SceneRenderer {
    pub(super) fn draw_reactive_tools<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        view: &FrameView,
        program: &'a super::pipeline::ReactiveProgram,
    ) -> RenderWorkStats {
        let routes = self.draw_routes(view.profile, view.output_slot as usize);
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
        let mut work = RenderWorkStats::default();
        let clipped = super::super::draw_routes::clip_runs(
            routes,
            &self.mesh,
            runs.chain(single),
            super::super::view_params::columns(view.raster_camera().view_projection()),
        );
        for (base, bins, page, cached_run) in clipped {
            let batch = &self.mesh.batches[base];
            let geometry = routes.geometry(&self.mesh, bins.start as usize);
            if batch.draw_domain != SceneDrawDomain::EditorOverlay
                || !batch.draw_domain.visible_in(view.profile)
                || batch.material.surface.alpha_mode == RenderAlphaMode::Blend
                || (style == CanvasDisplayStyle::Wireframe && !batch.always_shaded)
                || (bins.end - bins.start == 1 && geometry.triangles.is_empty())
            {
                continue;
            }
            let program = self
                .temporal_reactive
                .program_for(batch.wind_recipe.is_some(), program);
            work.resource_bind_calls +=
                self.bind_wind_scene(pass, uploads, batch.wind_recipe, view.output_slot, false);
            let surfaces = if routes.indirect() {
                program
                    .visible_surfaces
                    .as_ref()
                    .expect("真实Overlay可见列表程序")
            } else {
                &program.surfaces
            };
            pass.set_pipeline(
                &surfaces[usize::from(batch.double_sided) * 2
                    + usize::from(self.skin_mirrored(base, batch.mirrored))],
            );
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            self.geometry_pages.bind(page, pass, uploads);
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
            work.geometry_page_bind_calls += 1;
            work.resource_bind_calls += 1;
            work.pipeline_bind_calls += 1;
        }
        work
    }
}
