//! 每个获准图Pass仅消费同一当前owner；环境生成先于真正Main。
use super::super::{shadow_casters::ShadowCasterRouteInput, SceneRenderer};
use crate::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan, WgpuCanvasTarget},
    production::{ProductionPass, RenderWorkStats},
};

#[derive(Clone, Copy)]
pub(super) struct GraphPassInputs<'a> {
    pub views: &'a FrameViewsPlan,
    pub display_style: CanvasDisplayStyle,
    pub needs_visibility: bool,
    pub caster_inputs: &'a [ShadowCasterRouteInput],
    pub precipitation: super::super::pipeline::precipitation::PrecipitationDraw,
}

impl SceneRenderer {
    pub(super) fn execute_graph_pass(
        &mut self,
        pass: &ProductionPass,
        target: &mut WgpuCanvasTarget<'_>,
        uploads: &mut FrameUploads<'_>,
        inputs: GraphPassInputs<'_>,
    ) -> RenderWorkStats {
        let GraphPassInputs {
            views,
            display_style,
            needs_visibility,
            caster_inputs,
            precipitation,
        } = inputs;
        match pass {
            ProductionPass::AuthorComputeUpload
            | ProductionPass::AuthorCompute
            | ProductionPass::AuthorComputeReadback
            | ProductionPass::AuthorFullscreen => {
                unreachable!("作者Compute/Fullscreen图只由独立任务执行器消费")
            }
            ProductionPass::ParticleSimulation | ProductionPass::ParticleCompact => {
                self.particles.simulate(
                    target.encoder,
                    uploads,
                    *pass == ProductionPass::ParticleCompact,
                )
            }
            ProductionPass::ParticleDraw | ProductionPass::ParticleReactive => self.particles.draw(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("获准主附件"),
                views,
                *pass == ProductionPass::ParticleReactive,
            ),
            ProductionPass::OutputCapture => unreachable!("输出末置Pass仅由已注册同帧consumer执行"),
            // 原commit/replay已录Copy，图只声明同一次真实写，不重复编码。
            ProductionPass::SceneUpload => Default::default(),
            ProductionPass::HlodCutUpload => self.encode_hlod_catalogs(target.encoder, uploads),
            ProductionPass::Skinning => {
                self.encode_skinning(target.device, target.encoder, uploads)
            }
            ProductionPass::SheenEnvironmentCook => {
                let cook = self
                    .environment
                    .encode_sheen_environment(target.encoder, uploads);
                debug_assert_eq!(
                    cook.evaluation_count,
                    self.environment.stats().sheen_evaluation_count
                );
                debug_assert!(!cook.energy_cooked || cook.recipe_count != 0);
                crate::production::RenderWorkStats {
                    compute_dispatches: cook.recipe_count,
                    pipeline_bind_calls: cook.pipeline_bind_calls,
                    resource_bind_calls: cook.recipe_count,
                    ..Default::default()
                }
            }
            ProductionPass::ReflectionProbeCook => {
                let cook = self.environment.encode_probe_cook(
                    target.encoder,
                    uploads,
                    Some(&mut self.gpu_timer),
                );
                RenderWorkStats {
                    compute_dispatches: cook.recipe_count,
                    pipeline_bind_calls: cook.pipeline_bind_calls,
                    resource_bind_calls: cook.recipe_count,
                    ..Default::default()
                }
            }
            ProductionPass::EnvironmentCook => {
                let cook = self.environment.encode_cook(
                    target.encoder,
                    uploads,
                    Some(&mut self.gpu_timer),
                );
                let planned = self.environment.stats();
                debug_assert_eq!(cook.evaluation_count, planned.evaluation_count);
                debug_assert_eq!(cook.dfg_cooked, planned.dfg_cook_required);
                crate::production::RenderWorkStats {
                    compute_dispatches: cook.recipe_count,
                    pipeline_bind_calls: cook.pipeline_bind_calls,
                    resource_bind_calls: cook.recipe_count,
                    ..Default::default()
                }
            }
            ProductionPass::SeedSelection => self.encode_occlusion_selection(target, uploads),
            ProductionPass::OccluderDepth => self.encode_occlusion_depth(target, uploads, views),
            ProductionPass::HzbBuild => {
                self.encode_occlusion_pyramid(target.encoder, uploads, views)
            }
            ProductionPass::LocalLightTiles => self.encode_local_lights(target.encoder),
            ProductionPass::LocalLightClusterCount => self.encode_local_light_directory(
                target.encoder,
                super::super::light_clusters::DirectoryStage::Count,
            ),
            ProductionPass::LocalLightClusterScan => self.encode_local_light_directory(
                target.encoder,
                super::super::light_clusters::DirectoryStage::Scan,
            ),
            ProductionPass::LocalLightClusterScatter => self.encode_local_light_directory(
                target.encoder,
                super::super::light_clusters::DirectoryStage::Scatter,
            ),
            ProductionPass::GpuMeshLod => self.encode_mesh_lod(target, uploads),
            ProductionPass::GpuDrawCount if !self.lod_enabled && !needs_visibility => {
                Default::default()
            }
            ProductionPass::GpuDrawCount => self.encode_draw_count(target, uploads),
            ProductionPass::ShadowCasterSelection => {
                self.encode_shadow_caster_selection(target, uploads, caster_inputs)
            }
            ProductionPass::GpuVisibility if !needs_visibility => Default::default(),
            ProductionPass::GpuVisibility => {
                let work = self
                    .visibility
                    .as_ref()
                    .expect("帧图可见性能力已确认")
                    .encode_with_occlusion(
                        target.device,
                        target.encoder,
                        uploads,
                        &self.instance_buffers,
                        views.requests(),
                        Some(&mut self.gpu_timer),
                        Some(&self.occlusion_consumer),
                        self.hlod.flat(),
                    );
                self.pending_resource_updates
                    .spatial
                    .coarse_frame_copy_bytes = work.buffer_copy_bytes;
                work
            }
            ProductionPass::LocalShadowCasterSelection => self.local_shadows.encode_selection(
                target.device,
                target.encoder,
                uploads,
                &self.instance_buffers,
            ),
            ProductionPass::LocalShadowMap => self.draw_local_shadows(target.encoder, uploads),
            ProductionPass::ShadowMap => self.draw_shadow(target.encoder, uploads, views),
            ProductionPass::ScreenSurface => self.encode_surface_outputs(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("共享表面附件已经创建"),
                views,
                display_style,
            ),
            ProductionPass::ScreenSurfaceResolve => self.resolve_surface_outputs(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("共享表面附件已经创建"),
                views,
            ),
            ProductionPass::ScreenAo | ProductionPass::ScreenAoFilter => self.screen_ao.encode(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("AO 附件已获准"),
                views,
                *pass == ProductionPass::ScreenAoFilter,
            ),
            ProductionPass::HdrForward => self.draw_hdr(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("帧附件已经创建"),
                views,
                display_style,
                precipitation,
            ),
            ProductionPass::OpaqueSnapshot
            | ProductionPass::OpaquePyramid
            | ProductionPass::GlassForward
            | ProductionPass::HdrCoverageTransparent => {
                self.execute_glass_pass(*pass, target, uploads, views, display_style)
            }
            ProductionPass::TemporalReactive => self.encode_temporal_reactive(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("TAA反应附件已获准"),
                views,
                display_style,
                precipitation,
            ),
            ProductionPass::TemporalReactiveResolve => self.resolve_temporal_reactive(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("4×反应解析附件已获准"),
                views,
            ),
            ProductionPass::TemporalAa => self.encode_temporal_aa(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("HDR时域附件已获准"),
                views,
            ),
            ProductionPass::AuthorScenePost => {
                self.encode_author_post(target.encoder, uploads, views)
            }
            ProductionPass::BloomExtract
            | ProductionPass::BloomBlurHorizontal
            | ProductionPass::BloomBlurVertical => self.post.bloom_pass(
                target.encoder,
                uploads,
                self.targets.as_ref().expect("帧附件已经创建"),
                &self
                    .target_bindings
                    .as_ref()
                    .expect("帧附件绑定已经创建")
                    .post,
                views,
                *pass,
            ),
            ProductionPass::SpatialAa => self.post.spatial_aa(
                target,
                uploads,
                &self
                    .target_bindings
                    .as_ref()
                    .expect("帧附件绑定已经创建")
                    .post,
                views,
            ),
            ProductionPass::Tonemap => self.post.tonemap(
                target,
                uploads,
                &self
                    .target_bindings
                    .as_ref()
                    .expect("帧附件绑定已经创建")
                    .post,
                views,
            ),
            ProductionPass::TemporalCapture => {
                let sky_ready =
                    self.environment.temporal_sky_history_ready() && self.sky_bindings.is_some();
                self.encode_temporal_capture(target.device, target.encoder, sky_ready)
            }
        }
    }
}
