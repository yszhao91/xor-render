//! 已编译生产帧图到 wgpu RenderPass 的执行映射。

mod finish;
mod passes;
use web_time::Instant;

use crate::canvas_scene::CanvasDisplayStyle;
use crate::canvas_wgpu::WgpuCanvasTarget;
use crate::production::CpuPassTiming;

use super::stats::ResidentResourceStats;
use super::SceneRenderer;
use crate::canvas_wgpu::uploads::FrameUploads;

use crate::canvas_wgpu::views::FrameViewsPlan;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn render_views(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
        display_style: CanvasDisplayStyle,
        environment: &crate::canvas_scene::CanvasSceneEnvironment,
        simulation_time_seconds: f64,
    ) {
        let prepare_started = Instant::now();
        #[cfg(test)]
        eprintln!("实际场景帧执行开始");
        if !views.has_renderable_views() {
            self.observe_spatial_no_render();
            self.diagnostics.lightmap = self
                .materials
                .as_ref()
                .map_or(Default::default(), |m| m.lightmap_stats());
            self.diagnostics.lightmap.ready = 0;
            // 空视图也发布本次灯光提交事实；全局work仍保留最近Render历史。
            self.diagnostics.local_lighting = self.local_lighting.stats;
            self.diagnostics.local_shadows = self.local_shadows.diagnostics();
            self.diagnostics.environment = self.environment.stats();
            self.diagnostics.environment.bindings_created = 0;
            self.update_occlusion_diagnostics();
            return;
        }
        self.diagnostics.lightmap = self
            .materials
            .as_ref()
            .map_or(Default::default(), |m| m.lightmap_stats());
        let coating_created = self
            .materials
            .as_mut()
            .expect("已准入材质缓存")
            .prepare_deferred_coating(target.device, self.pipelines.coating_layout());
        let specular_created = self
            .materials
            .as_mut()
            .unwrap()
            .prepare_deferred_specular(target.device, self.pipelines.specular_layouts());
        let glass_created = self
            .materials
            .as_mut()
            .unwrap()
            .prepare_deferred_glass(target.device, self.pipelines.glass_layouts());
        let layers_created = self
            .materials
            .as_mut()
            .unwrap()
            .prepare_deferred_surface_layers(target.device, &self.pipelines);
        let control_created = self
            .materials
            .as_mut()
            .unwrap()
            .prepare_control_bindings(target.device, &self.pipelines);
        let lightmap_created = self.prepare_deferred_lightmaps(target.device);
        self.prepare_glass_background_bindings(target.device);
        self.pending_resource_updates.material_bindings_created += coating_created
            + specular_created
            + glass_created
            + layers_created
            + lightmap_created
            + control_created;
        self.prepare_moon(
            target.device,
            environment
                .active_moon_textures()
                .filter(|_| SceneRenderer::moon_demand(environment, views)),
        );
        let environment_bindings_created = self.prepare_environment_execution(target.device);
        let precipitation =
            super::pipeline::precipitation::PrecipitationDraw::from_environment(environment);
        assert!(
            self.mesh.transparent.is_empty() || self.pipelines.transparent.is_some(),
            "实际透明消费者必须在Scene提交前完成程序准备"
        );
        // 有效帧的Depth/Shadow/HDR/边线共用同一实际VB/IB版本，旧host持有期间不退款。
        assert!(self.materials.is_some(), "材质库须在执行前通过完整纹理准入");
        self.prepare_screen_ao_execution(target.device, target.encoder, uploads, views);
        // 环境/E与AO均已装配后，主族只绑定这一帧的真实配对快照。
        let layer_lighting_created = self.ensure_main_layer_lighting(target.device);
        self.local_shadows
            .write_params(target.encoder, uploads, views);
        self.write_scene_params(
            target.encoder,
            uploads,
            views,
            environment,
            simulation_time_seconds,
        );
        self.shadow_families
            .write_csm_params(target.encoder, uploads, &self.shadow_geometry);
        self.prepare_wind_bindings(target.device);
        let mut caster_inputs = self.shadow_caster_inputs(views);
        let shadow_work = self.prepare_shadow_work(uploads, views, &mut caster_inputs);
        if self.shadow_casters_active {
            self.shadow_casters
                .as_ref()
                .expect("已准入caster目录")
                .write_params(target.encoder, uploads, &caster_inputs);
        }
        // 可交换边线也消费可见段；混色线框保持来源直接路径，避免无消费者筛选。
        let needs_visibility = super::draw_count_frame::needs_visibility(
            &self.mesh,
            views,
            display_style,
            self.mesh.edges_share_tone(),
            self.mesh.has_highlight_edges(),
        );
        // 只复用已经成功提交的筛选及间接参数，照常执行主图与所有像素计算。
        let needs_visibility = needs_visibility && !self.reuse_visibility(uploads, views);
        if let Some(visibility) = self.visibility.as_ref().filter(|_| needs_visibility) {
            visibility.write_params(target.encoder, uploads, views);
        }
        self.post.update(
            target.encoder,
            uploads,
            self.config,
            [target.width, target.height],
            views,
            environment,
        );

        self.pending_resource_updates
            .preparation
            .canvas_target_uniform_prepare_cpu_ns += super::elapsed_ns(prepare_started);
        let started = Instant::now();
        let passes = self.graph.passes().to_vec();
        self.gpu_timer.begin_frame(
            target.device,
            target.queue,
            target.encoder,
            self.diagnostics.frame_index + 1,
            &passes,
        );
        self.gpu_timer
            .set_environment_batch(self.environment.batch_timing_context());
        let mut pass_timings = Vec::with_capacity(passes.len());
        for (index, pass) in passes.iter().enumerate() {
            #[cfg(test)]
            eprintln!("实际场景Pass开始：{pass:?}");
            self.gpu_timer.begin_pass(target.encoder, index);
            let pass_started = Instant::now();
            let work = self.execute_graph_pass(
                pass,
                target,
                uploads,
                passes::GraphPassInputs {
                    views,
                    display_style,
                    needs_visibility,
                    caster_inputs: &caster_inputs,
                    shadow_work: &shadow_work,
                    precipitation,
                },
            );
            pass_timings.push(CpuPassTiming {
                pass: *pass,
                encode_time_ns: pass_started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64,
                work,
            });
            self.gpu_timer.end_pass(target.encoder, index);
            #[cfg(test)]
            eprintln!("实际场景Pass完成：{pass:?}");
        }
        self.finish_frame_diagnostics(
            uploads,
            pass_timings,
            started,
            environment_bindings_created + layer_lighting_created,
            target.encoder,
        );
    }
}
