//! 缓存边索引的兼容性线框与交互轮廓 pass。

use crate::canvas_scene::CanvasDisplayStyle;
use crate::canvas_wgpu::uploads::FrameUploads;
use crate::canvas_wgpu::views::FrameView;
use crate::production::RenderWorkStats;

use super::draw_count::DrawCountRoute;
use super::materials::MaterialGpuCache;
use super::{SceneRenderer, draw_routes::SceneDrawRoutes};

impl SceneRenderer {
    pub(super) fn draw_edges<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        routes: SceneDrawRoutes<'a>,
        view: &FrameView,
    ) -> RenderWorkStats {
        if style == CanvasDisplayStyle::Shaded
            && (!view.highlight_interactions() || !self.mesh.has_highlight_edges())
        {
            // Fragment discard 不会免除顶点着色；无高亮时无需提交整场景边线。
            return Default::default();
        }
        let interchangeable = self.mesh.edges_share_tone();
        let has_owner_depth_edges = view.profile == crate::canvas::RenderCanvasProfile::Cad
            && self
                .mesh
                .edge_batches
                .iter()
                .any(|source| self.mesh.batches[source.batch].owner_edge_depth);
        if routes.indirect() && interchangeable && !has_owner_depth_edges {
            return self.draw_visible_edges(pass, materials, uploads, style, routes, view);
        }
        let mut work = RenderWorkStats::default();
        let mut direct_owner_pipeline = None;
        // 可交换的间接边线已走上面的GPU目录；其余保持原source顺序，CAD同样适用。
        // 混色Scene即使为了显式distance启用LOD表面，也不能把选择边线改为粗层/压缩顺序。
        let clip = super::mesh::patch_bounds::ClipContext::new(super::view_params::columns(
            view.raster_camera().view_projection(),
        ));
        for source in &self.mesh.edge_batches {
            let (base, instances) = (source.batch, source.instances.clone());
            if !clip.visible(&self.mesh, base) {
                continue;
            }
            let batch = &self.mesh.batches[base];
            if style == CanvasDisplayStyle::ShadedEdges
                && view.profile == crate::canvas::RenderCanvasProfile::Cad
                && batch.material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend
                && batch.primitive.contour_mask().is_some()
                && self.base_contour_material(&batch.material_key)
            {
                continue; // 同一Surface FS已绘真实来源侧，不再提交会竞争深度的LineList。
            }
            if !batch.primitive.is_surface()
                || batch.hlod_proxy
                || !batch.draw_domain.visible_in(view.profile)
                || batch.edge_indices.is_empty()
            {
                continue;
            }
            let owner_depth = view.profile == crate::canvas::RenderCanvasProfile::Cad
                && batch.owner_edge_depth
                && batch.wind_recipe.is_none();
            if owner_depth {
                if direct_owner_pipeline != Some(true) {
                    pass.set_pipeline(if style == CanvasDisplayStyle::Shaded {
                        &self.pipelines.owner_highlight_edges
                    } else {
                        &self.pipelines.owner_edges
                    });
                    work.pipeline_bind_calls += 1;
                    direct_owner_pipeline = Some(true);
                }
            } else if !self.mesh.wind_recipes.is_empty() {
                pass.set_pipeline(self.wind_edge_pipeline(
                    batch.wind_recipe.is_some(),
                    false,
                    style == CanvasDisplayStyle::Shaded,
                ));
                work.pipeline_bind_calls += 1;
                work.resource_bind_calls +=
                    self.bind_wind_scene(pass, uploads, batch.wind_recipe, view.output_slot, false);
                direct_owner_pipeline = None;
            } else if direct_owner_pipeline != Some(false) {
                pass.set_pipeline(if style == CanvasDisplayStyle::Shaded {
                    &self.pipelines.highlight_edges
                } else {
                    &self.pipelines.edges
                });
                work.pipeline_bind_calls += 1;
                direct_owner_pipeline = Some(false);
            }
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            work.resource_bind_calls += 1;
            // 来源实例优先；单片段继续ISM，不额外拆散实例调用。
            let fragments = self.mesh.base_fragments[base].clone();
            if fragments.end - fragments.start == 1 {
                work += self.draw_edge_fragments(pass, uploads, fragments, instances);
            } else {
                for instance in instances {
                    work += self.draw_edge_fragments(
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

    fn draw_edge_fragments<'a>(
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

impl SceneRenderer {
    fn draw_visible_edges<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        routes: SceneDrawRoutes<'a>,
        view: &FrameView,
    ) -> RenderWorkStats {
        let pipelines = self.pipelines.visible.as_ref().expect("间接边线能力已确认");
        pass.set_pipeline(if style == CanvasDisplayStyle::Shaded {
            &pipelines.highlight_edges
        } else {
            &pipelines.edges
        });
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            ..Default::default()
        };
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
        let clipped = super::draw_routes::clip_runs(
            routes,
            &self.mesh,
            runs.chain(single),
            super::view_params::columns(view.raster_camera().view_projection()),
        );
        for (base, bins, page, cached_run) in clipped {
            let batch = &self.mesh.batches[base];
            let geometry = routes.geometry(&self.mesh, bins.start as usize);
            if !batch.primitive.is_surface()
                || !batch.draw_domain.visible_in(view.profile)
                || (bins.end - bins.start == 1 && geometry.edges.is_empty())
            {
                continue;
            }
            if !self.mesh.wind_recipes.is_empty() {
                pass.set_pipeline(self.wind_edge_pipeline(
                    batch.wind_recipe.is_some(),
                    true,
                    style == CanvasDisplayStyle::Shaded,
                ));
                work.pipeline_bind_calls += 1;
                work.resource_bind_calls +=
                    self.bind_wind_scene(pass, uploads, batch.wind_recipe, view.output_slot, false);
            }
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            self.geometry_pages.bind(page, pass, uploads);
            work.geometry_page_bind_calls += 1;
            work += routes.draw_run(
                pass,
                view.output_slot as usize,
                bins,
                true,
                cached_run,
                uploads,
            );
            work.resource_bind_calls += 1;
            // 实际线数由 GPU 筛选后决定，未回读时不把候选数冒充提交量。
        }
        work
    }
}
