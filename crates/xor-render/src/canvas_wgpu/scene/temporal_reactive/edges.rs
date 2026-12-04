//! 与主图相同的边线资格、原source顺序、LOD/Count页内真实目录。
use super::super::{SceneRenderer, draw_count::DrawCountRoute, materials::MaterialGpuCache};
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{uploads::FrameUploads, views::FrameView},
    production::RenderWorkStats,
};

impl SceneRenderer {
    pub(super) fn draw_reactive_edges<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        view: &FrameView,
        program: &'a super::pipeline::ReactiveProgram,
    ) -> RenderWorkStats {
        if style == CanvasDisplayStyle::Shaded
            && (!view.highlight_interactions() || !self.mesh.has_highlight_edges())
        {
            return Default::default();
        }
        let highlight = usize::from(style == CanvasDisplayStyle::Shaded);
        let routes = self.draw_routes(view.profile, view.output_slot as usize);
        if routes.indirect() && self.mesh.edges_share_tone() {
            pass.set_pipeline(
                &program.visible_edges.as_ref().expect("实际间接边线布局")[highlight],
            );
            let cached = routes.runs(&self.mesh).map(|runs| &runs.edges[..]);
            let runs = cached
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(ordinal, run)| {
                    (
                        run.base_batch as usize,
                        run.bins.clone(),
                        run.page,
                        Some((DrawCountRoute::Edges, ordinal)),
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
            let mut work = RenderWorkStats {
                pipeline_bind_calls: 1,
                ..Default::default()
            };
            let clipped = super::super::draw_routes::clip_runs(
                routes,
                &self.mesh,
                runs.chain(single),
                super::super::view_params::columns(view.raster_camera().view_projection()),
            );
            for (base, bins, page, cached_run) in clipped {
                let batch = &self.mesh.batches[base];
                let geometry = routes.geometry(&self.mesh, bins.start as usize);
                if !batch.draw_domain.visible_in(view.profile)
                    || (bins.end - bins.start == 1 && geometry.edges.is_empty())
                {
                    continue;
                }
                let selected = self
                    .temporal_reactive
                    .program_for(batch.wind_recipe.is_some(), program);
                pass.set_pipeline(
                    &selected.visible_edges.as_ref().expect("实际Wind边线可见族")[highlight],
                );
                work.pipeline_bind_calls += 1;
                work.resource_bind_calls +=
                    self.bind_wind_scene(pass, uploads, batch.wind_recipe, view.output_slot, false);
                pass.set_bind_group(
                    1,
                    materials.bind_group_with_resources(&batch.material_key, uploads),
                    &[],
                );
                self.geometry_pages.bind(page, pass, uploads);
                work.geometry_page_bind_calls += 1;
                work.resource_bind_calls += 1;
                work += routes.draw_run(
                    pass,
                    view.output_slot as usize,
                    bins,
                    true,
                    cached_run,
                    uploads,
                );
            }
            return work;
        }
        pass.set_pipeline(&program.edges[highlight]);
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            ..Default::default()
        };
        let clip = super::super::mesh::patch_bounds::ClipContext::new(
            super::super::view_params::columns(view.raster_camera().view_projection()),
        );
        for source in &self.mesh.edge_batches {
            if !clip.visible(&self.mesh, source.batch) {
                continue;
            }
            let batch = &self.mesh.batches[source.batch];
            if batch.hlod_proxy
                || !batch.draw_domain.visible_in(view.profile)
                || batch.edge_indices.is_empty()
            {
                continue;
            }
            let selected = self
                .temporal_reactive
                .program_for(batch.wind_recipe.is_some(), program);
            pass.set_pipeline(&selected.edges[highlight]);
            work.pipeline_bind_calls += 1;
            work.resource_bind_calls +=
                self.bind_wind_scene(pass, uploads, batch.wind_recipe, view.output_slot, false);
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            work.resource_bind_calls += 1;
            let fragments = self.mesh.base_fragments[source.batch].clone();
            if fragments.end - fragments.start == 1 {
                work += self.reactive_edge_fragments(
                    pass,
                    uploads,
                    fragments,
                    source.instances.clone(),
                );
            } else {
                for instance in source.instances.clone() {
                    work += self.reactive_edge_fragments(
                        pass,
                        uploads,
                        fragments.clone(),
                        instance..instance + 1,
                    );
                }
            }
        }
        work
    }
    fn reactive_edge_fragments<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        fragments: std::ops::Range<u32>,
        instances: std::ops::Range<u32>,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        for bin in fragments {
            let geometry = &self.mesh.base_bins[bin as usize].geometry;
            if geometry.edges.is_empty() {
                continue;
            }
            self.geometry_pages.bind(geometry.page, pass, uploads);
            pass.draw_indexed(geometry.edges.clone(), 0, instances.clone());
            work.geometry_page_bind_calls += 1;
            work.indexed(
                geometry.edges.end - geometry.edges.start,
                instances.end - instances.start,
                true,
            );
        }
        work
    }
}
