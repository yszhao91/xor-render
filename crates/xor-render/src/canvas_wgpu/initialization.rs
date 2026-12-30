//! 共享Canvas渲染器初始化装配。
use super::*;
pub(super) mod timing;
use timing::CreationTiming;

impl WgpuCanvasRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, sample_count: u32) -> Self {
        Self::with_config(
            device,
            format,
            sample_count,
            ProductionRendererConfig::default(),
        )
    }

    /// 使用显式质量配置创建生产渲染器。
    pub fn with_config(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
        config: ProductionRendererConfig,
    ) -> Self {
        Self::try_with_config(device, format, sample_count, config)
            .expect("渲染器构造失败；低预算宿主请使用try_with_config接收结构化错误")
    }

    /// 裸设备兼容入口也在GPU分配前验证配置和固定参数额度。
    pub fn try_with_config(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
        config: ProductionRendererConfig,
    ) -> Result<Self, CanvasRenderError> {
        if config.scene_msaa != crate::production::SceneMsaaMode::Disabled {
            return Err(CanvasRenderError::UnsupportedSceneMsaa {
                reason: "场景MSAA必须使用实际共享GPU Context准入",
            });
        }
        SceneRenderer::validate_scene_vertex_layout(device)?;
        Self::from_device(device, format, sample_count, config, false, None, None)
    }

    pub(super) fn from_device(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
        config: ProductionRendererConfig,
        multi_draw_authorized: bool,
        cpu_profile: Option<&SceneCpuProfile>,
        source_context: Option<&xor_gpu::GpuContext>,
    ) -> Result<Self, CanvasRenderError> {
        super::async_support::wait_native(Self::from_device_async(
            device,
            format,
            sample_count,
            config,
            multi_draw_authorized,
            cpu_profile,
            source_context,
        ))
    }

    pub(super) async fn from_device_async(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
        config: ProductionRendererConfig,
        multi_draw_authorized: bool,
        cpu_profile: Option<&SceneCpuProfile>,
        source_context: Option<&xor_gpu::GpuContext>,
    ) -> Result<Self, CanvasRenderError> {
        let shader_target = match source_context {
            Some(context) => super::shader_target::available_target(context),
            None => super::shader_target::device_target(device, wgpu::DownlevelFlags::empty()),
        }
        .map_err(|error| CanvasRenderError::ProgramPreparationFailed {
            stage: "renderer shader target",
            reason: error.to_string(),
        })?;
        let sample_count = sample_count.max(1);
        let mut timing = timing::CreationTiming::begin(
            source_context,
            format,
            sample_count,
            config,
            cpu_profile.is_some(),
        );
        let result = super::scene::checked_program_creation_profiled_async(
            device,
            "renderer initial resources and programs",
            &mut timing,
            |timing| {
                let mut scene = SceneRenderer::new(
                    device,
                    format,
                    sample_count,
                    config,
                    multi_draw_authorized,
                    cpu_profile,
                    timing,
                )?;
                scene.install_shader_target(shader_target)?;
                let started = timing.start();
                let renderer = Self {
                    gpu_context: None,
                    scene: Box::new(scene),
                    camera: OrbitCamera::default(),
                    interaction: SceneInteractionController::default(),
                    view_interactions: super::view_interaction::ViewInteractions::default(),
                    temporal_sample_ordinal: 0,
                    scene_snapshot: CanvasSceneSnapshot::default(),
                    world_frame: cpu_profile
                        .map_or_else(Default::default, SceneCpuProfile::world_frame),
                    world_source_active: false,
                    camera_rebind_required: false,
                    lightmap_source: Default::default(),
                    simulation_time_seconds: 0.0,
                    pending_world_cancellations: Vec::new(),
                    scene_revision: 0,
                    shadow_asset_revision: 0,
                    shadow_texture_revision: 0,
                    source_cursor: None,
                    object_indices: HashMap::new(),
                    pending_instances: HashSet::new(),
                    asset_snapshot: RenderAssetSnapshot::default(),
                    gizmo_mode: cpu_profile.map_or(CanvasGizmoMode::Hidden, SceneCpuProfile::gizmo),
                    interaction_mode: CanvasInteractionMode::Navigate,
                    display_style: CanvasDisplayStyle::default(),
                    interaction_highlights: true,
                    guides: Default::default(),
                    scene_dirty: true,
                    lighting_dirty: true,
                    temporal_shading_dirty: true,
                    assets_dirty: true,
                    texture_residency_dirty: false,
                    texture_residency_error: None,
                    environment_source_dirty: true,
                    environment_params_dirty: true,
                    format,
                    sample_count,
                    upload_pool: {
                        let pool = CreationTiming::factory(
                            Some(&mut *timing),
                            "canvas_state_and_uploads",
                            "upload_pool",
                            "resource_factory",
                            "pool",
                            || {
                                uploads::FrameUploadPool::new(
                                    device,
                                    config.sanitized().upload_staging_budget_bytes,
                                    config.sanitized().max_pending_upload_frames,
                                )
                            },
                        );
                        if timing.enabled() {
                            pool.with_scatter_profiled(
                                device,
                                config.gpu_scatter_uploads,
                                Some(&mut *timing),
                            )
                        } else {
                            pool.with_scatter(device, config.gpu_scatter_uploads)
                        }
                    },
                };
                timing.record("canvas_state_and_uploads", started);
                Ok(renderer)
            },
        )
        .await
        .and_then(|candidate| candidate);
        timing.finish(result.is_ok());
        result
    }
}
