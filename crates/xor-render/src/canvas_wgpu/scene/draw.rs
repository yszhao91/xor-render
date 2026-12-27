//! 实际阴影、表面和边线绘制及 API 工作量统计。
use super::pipeline::passes::CAMERA_DEPTH_CLEAR;
use super::post_pipeline::set_viewport;
use super::targets::FrameTargets;
use super::SceneRenderer;
use crate::canvas::RenderCanvasProfile;
use crate::canvas_scene::CanvasDisplayStyle;
use crate::canvas_wgpu::uploads::FrameUploads;
use crate::canvas_wgpu::views::FrameViewsPlan;
use crate::production::RenderWorkStats;

impl SceneRenderer {
    pub(super) fn draw_hdr(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        display_style: CanvasDisplayStyle,
        precipitation: super::pipeline::precipitation::PrecipitationDraw,
    ) -> RenderWorkStats {
        let materials = self.materials.as_ref().expect("材质库须先通过整体准入");
        let mut work = RenderWorkStats::default();
        // 只复用本帧已解析的原生逐样本深度。透射按样本回退，作者线与CAD顺序
        // 不承担主图深度合同；这些情形即使共用物理附件，也先清零并完整绘制。
        let prefilled = targets.screen_ao_enabled()
            && self.graph.screen_ao_layout().enabled()
            && self.graph.auxiliary_outputs_layout().shared_main_depth
            && !self.mesh.has_authored_lines
            && !self.mesh.indices.is_empty()
            && views.views().iter().all(|v| {
                v.profile != RenderCanvasProfile::Cad
                    && v.auxiliary_outputs.depth
                    && v.auxiliary_outputs.normal_roughness
                    && (v.profile == RenderCanvasProfile::Game
                        || display_style != CanvasDisplayStyle::Wireframe)
            });
        #[cfg(debug_assertions)]
        let mut stats = super::gpu_timing::raster::RasterStudy::new(
            uploads,
            self.diagnostics.frame_index,
            "HdrForward",
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Xor HDR Forward PBR pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.hdr_attachment(),
                resolve_target: targets.hdr_resolve_target(),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    // Resolve保留1×HDR输出，多采样颜色本体无后续消费者。
                    store: if targets.scene_sample_count() > 1 && !self.glass.active {
                        wgpu::StoreOp::Discard
                    } else {
                        wgpu::StoreOp::Store
                    },
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations {
                    load: if prefilled {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(CAMERA_DEPTH_CLEAR)
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if prefilled && self.glass.active {
            work += self.reopen_transmission(&mut pass, uploads);
        }
        for view in views.views() {
            let slot = view.output_slot as usize;
            let profile = view.profile;
            // Game不继承编辑器全局线框模式；共享Scene的编辑状态仍完整保留。
            let style = if profile == RenderCanvasProfile::Game {
                CanvasDisplayStyle::Shaded
            } else {
                display_style
            };
            let transparent = super::mesh::transparent::ordered_for_view(
                &self.mesh,
                &view.camera,
                view.visibility_distance,
            );
            set_viewport(&mut pass, view.rect);
            // 主深度已回退透射样本，水后天空与不透明颜色仍可正常绘制。
            // 在透射快照之前、降水和 Blend 之前，用真正的不透明主深度画天空。
            let late_sky = !prefilled
                && super::ScenePipelines::sky_under(self.config)
                && (self.moon_bindings.is_none() || self.cloud_composite().is_some())
                && !self.mesh.indices.is_empty()
                && views.views().len() == 1
                && profile != RenderCanvasProfile::Cad
                && style != CanvasDisplayStyle::Wireframe;
            if !late_sky {
                work += self.draw_background(&mut pass, uploads, view, prefilled);
            }
            if self.mesh.indices.is_empty() {
                if profile != RenderCanvasProfile::Cad {
                    work +=
                        self.draw_precipitation(&mut pass, view.output_slot, precipitation, false);
                }
                continue;
            }
            let split = self
                .target_bindings
                .as_ref()
                .and_then(|b| b.split.as_ref())
                .filter(|_| {
                    prefilled
                        && views.views().len() == 1
                        && matches!(
                            profile,
                            RenderCanvasProfile::Game | RenderCanvasProfile::Scene3D
                        )
                        && style == CanvasDisplayStyle::Shaded
                        && self
                            .surface_outputs
                            .supports_transmission(&self.mesh, view.auxiliary_outputs)
                        && self.local_shadow_lighting_snapshot().is_none()
                        && !self.environment.reflection_probes_enabled()
                });
            #[cfg(debug_assertions)]
            if self.pipelines.split.is_some()
                && (self.diagnostics.frame_index == 32
                    || (profile == RenderCanvasProfile::Game
                        && self.diagnostics.frame_index.is_multiple_of(256)))
            {
                eprintln!(
                    "[OpaqueLight] active={} deferred={} covered={} final_receiver={} wind_ids={} filter_wind={} reuse_groups={} profile={profile:?} prefilled={prefilled} style={style:?} glass={} local={} probes={}",
                    split.is_some(), self.pipelines.split.as_ref().is_some_and(|p|p.deferred), self.pipelines.split.as_ref().is_some_and(|p|p.covered), self.pipelines.split.as_ref().is_some_and(|p|p.final_receiver), self.pipelines.split.as_ref().is_some_and(|p|p.wind_ids), self.pipelines.split.as_ref().is_some_and(|p|p.filter_wind), self.pipelines.split.as_ref().is_some_and(|p|p.reuse_groups), self.glass.active, self.local_shadow_lighting_snapshot().is_some(),
                    self.environment.reflection_probes_enabled()
                );
            }
            if let Some(group) = split {
                let program = self.pipelines.split.as_ref().unwrap();
                pass.set_pipeline(&program.resolve);
                if program.deferred {
                    pass.set_bind_group(
                        0,
                        self.light_binding(slot).gpu(),
                        &[self.view_uniforms.offset(view.output_slot)],
                    );
                    pass.set_bind_group(1, group, &[]);
                    let (light, offsets) = self.main_layer_lighting_for_view(view.output_slot, 2);
                    pass.set_bind_group(2, light, offsets);
                    self.retain_main_layer_lighting(view.output_slot, 2, uploads);
                    work.resource_bind_calls += 2;
                } else {
                    pass.set_bind_group(0, group, &[]);
                }
                pass.draw(0..3, 0..1);
                work.fullscreen();
                work.pipeline_bind_calls += 1;
                work.resource_bind_calls += 1;
            }
            pass.set_bind_group(
                0,
                self.light_binding(slot).gpu(),
                &[self.view_uniforms.offset(view.output_slot)],
            );
            self.light_binding(slot).retain_resources(uploads);
            self.retain_lighting_for_view(view.output_slot, uploads);
            pass.set_bind_group(
                2,
                self.lighting_bindings_for_view(view.output_slot),
                self.lighting_dynamic_offsets_for_view(view.output_slot),
            );
            work.resource_bind_calls += 2;
            self.bind_instance_attributes(&mut pass, uploads);
            let routes = self.draw_routes(profile, slot);
            let ordered = profile == RenderCanvasProfile::Cad;
            work += if ordered {
                self.draw_ordered_surfaces(
                    &mut pass,
                    materials,
                    uploads,
                    style,
                    view.output_slot,
                    super::view_params::columns(view.raster_camera().view_projection()),
                )
            } else {
                self.draw_surfaces(
                    &mut pass,
                    materials,
                    uploads,
                    style,
                    routes,
                    view,
                    split.is_some(),
                    #[cfg(debug_assertions)]
                    stats.as_mut(),
                )
            };
            if late_sky {
                work += self.draw_background(&mut pass, uploads, view, true);
            }
            if profile != RenderCanvasProfile::Cad {
                work += self.draw_precipitation(&mut pass, view.output_slot, precipitation, false);
            }
            if !self.glass.active {
                work += self.draw_transparent(
                    &mut pass,
                    materials,
                    uploads,
                    &transparent,
                    style,
                    profile,
                    view.output_slot,
                );
            }
            // 边线仍用原基础G2，不能继承刚绘制surface扩展族的布局。
            pass.set_bind_group(
                2,
                self.lighting_bindings_for_view(view.output_slot),
                self.lighting_dynamic_offsets_for_view(view.output_slot),
            );
            work.resource_bind_calls += 1;
            work += self.draw_edges(&mut pass, materials, uploads, style, routes, view);
            work += self.draw_authored_lines(&mut pass, uploads, view);
            work += self.draw_interaction_feedback(&mut pass, uploads, view);
        }
        #[cfg(debug_assertions)]
        if let Some(stats) = stats {
            drop(pass);
            stats.finish(encoder);
        }
        work
    }

    fn draw_background<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        view: &crate::canvas_wgpu::views::FrameView,
        depth_test: bool,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let slot = view.output_slot as usize;
        let profile = view.profile;
        let clouds = self.cloud_composite();
        // CAD 视口由 xor-ui Canvas 提供稳定的中性底色；天空渐变只属于场景与游戏域。
        pass.set_pipeline(if profile == RenderCanvasProfile::Cad {
            &self.pipelines.cad_background
        } else if let Some((pipeline, _)) = clouds {
            pipeline
        } else if self.moon_bindings.is_some() {
            &self.pipelines.moon.as_ref().expect("已准入月面管线").gpu
        } else {
            &self.pipelines.sky
        });
        self.light_binding(slot).retain_resources(uploads);
        pass.set_bind_group(
            0,
            self.light_binding(slot).gpu(),
            &[self.view_uniforms.offset(view.output_slot)],
        );
        work.resource_bind_calls += 1;
        if profile != RenderCanvasProfile::Cad {
            if let Some((_, group)) = clouds {
                if let Some(moon) = &self.moon_bindings {
                    moon.bind(pass, uploads);
                    work.resource_bind_calls += 1;
                    pass.set_bind_group(2, group, &[]);
                } else {
                    pass.set_bind_group(1, group, &[]);
                }
                work.resource_bind_calls += 1;
            } else if let Some(moon) = &self.moon_bindings {
                moon.bind(pass, uploads);
                work.resource_bind_calls += 1;
            } else if let Some(sky) = &self.sky_bindings {
                sky.bind(pass, uploads);
                work.resource_bind_calls += 1;
            }
        }
        pass.draw(if depth_test { 3..6 } else { 0..3 }, 0..1);
        work.pipeline_bind_calls += 1;
        work.fullscreen();
        work
    }
}
