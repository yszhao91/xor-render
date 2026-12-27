//! 重放主图真实不透明集合；同版物理页、可见目录与Count兼容段，不生成另一个筛选器。
use super::super::programs::SurfaceProducerProgram;
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{scene::SceneRenderer, uploads::FrameUploads, views::FrameView},
    production::RenderWorkStats,
};

impl SceneRenderer {
    #[cfg_attr(
        debug_assertions,
        expect(clippy::too_many_arguments, reason = "调试附加管线统计查询")
    )]
    pub(super) fn draw_surface_output_routes<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        style: CanvasDisplayStyle,
        view: &FrameView,
        program: &'a SurfaceProducerProgram,
        record_ids: bool,
        #[cfg(debug_assertions)] mut stats: Option<
            &mut super::super::super::gpu_timing::raster::RasterStudy,
        >,
    ) -> RenderWorkStats {
        use super::super::super::draw_count::DrawCountRoute;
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
        let separate = self.glass.active
            && self
                .target_bindings
                .as_ref()
                .is_some_and(|b| b.split.is_some());
        let mut work = RenderWorkStats::default();
        // 预写只覆盖可证明与主表面同源的内建风动物体。主绘制保留原相等深度的获胜顺序。
        let depth = style == CanvasDisplayStyle::Shaded
            && self.pipelines.split.as_ref().is_some_and(|p| p.covered)
            && !self.mesh.wind_recipes.is_empty()
            && self
                .target_bindings
                .as_ref()
                .is_some_and(|b| b.split.is_some());
        let taa = self
            .targets
            .as_ref()
            .and_then(|t| t.auxiliary.as_ref())
            .is_some_and(|t| t.views().predicted_previous_depth_source.is_some());
        #[cfg(debug_assertions)]
        let mut compact_calls = 0usize;
        let mut reading_ids = false;
        let phases = if record_ids {
            0..=0
        } else {
            (if depth { 0 } else { 1 })..=if separate { 2 } else { 1 }
        };
        for phase in phases {
            let prepass = phase == 0;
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

            let materials = self.materials.as_ref().expect("同版实际材质库");
            let clipped = super::super::super::draw_routes::clip_runs(
                routes,
                &self.mesh,
                runs.chain(single),
                super::super::super::view_params::columns(view.raster_camera().view_projection()),
            );
            use crate::canvas_wgpu::scene::draw_routes::RasterBindings;
            let mut bindings = if prepass {
                RasterBindings::depth(self)
            } else {
                RasterBindings::surface()
            };
            let packed = prepass && self.pipelines.split.as_ref().is_some_and(|p| p.packed);
            bindings.positions(packed);
            let positions = prepass
                && self
                    .pipelines
                    .split
                    .as_ref()
                    .is_some_and(|p| p.position_depth);
            use crate::canvas_wgpu::scene::draw_routes::rebind;
            let reuse = self
                .pipelines
                .split
                .as_ref()
                .is_some_and(|p| p.reuse_groups);
            let (mut last_wind, mut last_material) = (None, None);
            for (base, bins, page, cached_run) in clipped {
                let batch = &self.mesh.batches[base];
                let eligible_wind = super::compact::builtin(batch);
                if prepass
                    && (!eligible_wind
                        || (positions && !batch.opaque_wind_depth())
                        || (packed
                            && self.mesh.geometry_pages[page.0 as usize]
                                .positions
                                .is_empty()))
                {
                    continue;
                }
                if separate && batch.material_key.glass() != (phase == 2) {
                    continue;
                }
                let geometry = routes.geometry(&self.mesh, bins.start as usize);
                if (!routes.indirect() && batch.hlod_proxy)
                    || !super::eligible(batch, style)
                    || (bins.end - bins.start == 1 && geometry.triangles.is_empty())
                {
                    continue;
                }
                let dynamic = program.outputs.motion_vectors
                    && self.geometry_pages.has_skin_page(page.0 as usize);
                let program = if batch.wind_recipe.is_some() {
                    self.surface_outputs
                        .wind_program(program.outputs, taa, dynamic)
                } else if dynamic {
                    self.surface_outputs.dynamic_program(program.outputs, taa)
                } else {
                    program
                };
                if dynamic {
                    self.bind_skin_previous(page.0 as usize, pass, uploads);
                }
                if program.outputs.object_id && !self.pipelines.storage_instances {
                    self.surface_identity.as_ref().unwrap().bind_slot(
                        pass,
                        uploads,
                        if dynamic { 3 } else { 2 },
                    );
                }
                let raster = crate::canvas_wgpu::scene::pipeline::raster::slot(
                    batch.double_sided,
                    self.skin_mirrored(base, batch.mirrored),
                );
                // 预写和过滤必须选择完全相同的批次。其他批次沿用原入口和运动绑定。
                let winner = program
                    .winner
                    .as_ref()
                    .filter(|_| !prepass && eligible_wind && style == CanvasDisplayStyle::Shaded);
                let compact = self
                    .pipelines
                    .split
                    .as_ref()
                    .is_some_and(|p| p.compact_wind);
                let winner = winner.filter(|_| {
                    !compact
                        || super::compact::eligible(
                            self,
                            bins.clone()
                                .map(|i| routes.base_batch(&self.mesh, i as usize)),
                        )
                });
                #[cfg(debug_assertions)]
                if compact && winner.is_some() {
                    compact_calls += 1;
                }
                let next_ids = winner.is_some() && !compact;
                if reading_ids != next_ids {
                    reading_ids = next_ids;
                    self.surface_outputs
                        .motion_bindings
                        .as_ref()
                        .unwrap()
                        .select(pass, view.output_slot, reading_ids);
                    work.resource_bind_calls += 1;
                }
                let selected = if let Some(winner) = winner {
                    winner.select(routes.indirect(), raster)
                } else if prepass {
                    let Some(coverage) = &program.coverage else {
                        continue;
                    };
                    coverage.select(routes.indirect(), raster)
                } else {
                    program.retain_author(&batch.material_key, raster, uploads);
                    program.get_for_material(
                        routes.indirect(),
                        batch.double_sided,
                        self.skin_mirrored(base, batch.mirrored),
                        &batch.material_key,
                    )
                };
                let changed = bindings.pipeline(pass, selected, &mut work);
                if rebind(&mut last_wind, batch.wind_recipe, changed, reuse) {
                    work.resource_bind_calls += self.bind_wind_scene(
                        pass,
                        uploads,
                        batch.wind_recipe,
                        view.output_slot,
                        false,
                    );
                }
                if rebind(&mut last_material, &batch.material_key, changed, reuse) {
                    pass.set_bind_group(
                        1,
                        if program.retains_program(&batch.material_key, raster)
                            && batch.material_key.control_key().is_none()
                        {
                            super::super::import_resources::bind_group(
                                materials,
                                &batch.material_key,
                                uploads,
                                super::super::import_resources::family(&batch.material_key),
                            )
                        } else if program.retains_program(&batch.material_key, raster)
                            && batch.material_key.control_key().is_some()
                        {
                            materials
                                .control_bind_group_with_resources(&batch.material_key, uploads)
                        } else {
                            materials.bind_group_with_resources(&batch.material_key, uploads)
                        },
                        &[],
                    );
                    work.resource_bind_calls += 1;
                }
                bindings.geometry(self, page, pass, uploads, &mut work);
                #[cfg(debug_assertions)]
                if let Some(stats) = stats.as_mut() {
                    stats.select(
                        pass,
                        batch.wind_recipe.is_some(),
                        batch.material_key.normal_key().is_some(),
                    );
                }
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
            }
        }
        if reading_ids {
            self.surface_outputs
                .motion_bindings
                .as_ref()
                .unwrap()
                .select(pass, view.output_slot, false);
            work.resource_bind_calls += 1;
        }
        #[cfg(debug_assertions)]
        if let Some(stats) = stats {
            if compact_calls > 0 {
                eprintln!("[WindMaterial] compact_calls={compact_calls}");
            }
            stats.close(pass);
        }
        work
    }
}
