//! 两个平台只适配目标附件；场景、创建、异步校验和共享帧提交完全相同。
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};
use xor_render::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasRenderer},
    production::ProductionRendererConfig,
};
#[cfg(target_arch = "wasm32")]
#[path = "bench.rs"]
mod bench;
#[path = "../shared/environment_ready.rs"]
mod environment_ready;
#[path = "frame.rs"]
mod frame;
#[path = "../web_scene/helpers.rs"]
mod helpers;
#[path = "../shared/model_payload.rs"]
pub(super) mod model_payload;
#[path = "../web_scene/quality.rs"]
pub(super) mod quality;
#[path = "../web_scene/studio.rs"]
mod studio;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use studio::DEFAULT_XSL;

pub(super) fn instance() -> GpuInstance {
    GpuInstance::new(wgpu::InstanceDescriptor {
        #[cfg(target_arch = "wasm32")]
        backends: wgpu::Backends::BROWSER_WEBGPU,
        #[cfg(not(target_arch = "wasm32"))]
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

pub(super) async fn context(
    instance: GpuInstance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<Arc<GpuContext>, String> {
    GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
        },
        |adapter| {
            let limits = adapter.limits();
            wgpu::DeviceDescriptor {
                label: Some("Xor public generated scene"),
                // 只请求实际提供的上限；原 renderer 仍检查每种资源/材质的必要能力。
                required_limits: wgpu::Limits {
                    max_sampled_textures_per_shader_stage: limits
                        .max_sampled_textures_per_shader_stage
                        .min(32),
                    max_samplers_per_shader_stage: limits.max_samplers_per_shader_stage.min(18),
                    max_uniform_buffers_per_shader_stage: limits
                        .max_uniform_buffers_per_shader_stage
                        .min(12),
                    max_dynamic_uniform_buffers_per_pipeline_layout: limits
                        .max_dynamic_uniform_buffers_per_pipeline_layout
                        .min(5),
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    )
    .await
    .map_err(|error| error.to_string())
}

pub(super) struct Demo {
    pub context: Arc<GpuContext>,
    renderer: WgpuCanvasRenderer,
    format: wgpu::TextureFormat,
    config: Option<super::scene::SceneConfig>,
    inputs: studio::StudioInputs,
    helpers: [bool; 2],
    #[cfg(target_arch = "wasm32")]
    queue_waits: u64,
    #[cfg(target_arch = "wasm32")]
    preparation_waits: u64,
}

impl Demo {
    /// 示例显式环境开关；在原候选上校验再发布，资产/修订仍归原Owner。
    #[cfg(target_arch = "wasm32")]
    pub fn set_environment_enabled(&mut self, enabled: bool) -> Result<(), String> {
        let mut candidate = self.inputs.clone();
        candidate.environment.mode = if !enabled {
            xor_render::canvas_scene::EnvironmentMode::Disabled
        } else if candidate.environment.asset_key.is_some() {
            xor_render::canvas_scene::EnvironmentMode::HdrIbl
        } else {
            xor_render::canvas_scene::EnvironmentMode::Preview
        };
        candidate
            .environment
            .validate()
            .map_err(|error| error.to_string())?;
        self.publish(candidate, self.config, self.helpers)
    }
    pub async fn new(
        context: Arc<GpuContext>,
        format: wgpu::TextureFormat,
        config: ProductionRendererConfig,
    ) -> Result<Self, String> {
        let mut renderer = WgpuCanvasRenderer::try_with_context_async(&context, format, 1, config)
            .await
            .map_err(|error| error.to_string())?;
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.replace_scene(super::scene::scene());
        Ok(Self {
            context,
            renderer,
            format,
            config: None,
            inputs: Default::default(),
            helpers: [false; 2],
            #[cfg(target_arch = "wasm32")]
            queue_waits: 0,
            #[cfg(target_arch = "wasm32")]
            preparation_waits: 0,
        })
    }

    /// Web 参数更新复用已有设备、renderer 和几何缓存；相机改变只写入下一帧请求。
    pub fn configure(&mut self, config: super::scene::SceneConfig) -> Result<(), String> {
        self.publish(self.inputs.clone(), Some(config), self.helpers)
    }

    /// 辅助物只追加到展示快照，不修改模型、材质或作者输入。
    #[cfg(target_arch = "wasm32")]
    pub fn set_helpers(&mut self, grid: bool, axes: bool) -> Result<(), String> {
        self.publish(self.inputs.clone(), self.config, [grid, axes])
    }

    pub fn apply_xsl(&mut self, source: &str) -> Result<serde_json::Value, String> {
        if !self.inputs.xsl_editable() {
            return Err("当前展示保留原材质；请切换lab编辑该实验室的XSL程序".into());
        }
        let mut candidate = self.inputs.clone();
        let receipt = candidate.apply_xsl(source)?;
        self.publish(candidate, self.config, self.helpers)?;
        Ok(receipt)
    }

    pub fn load_environment(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut candidate = self.inputs.clone();
        candidate.load_environment(bytes)?;
        self.publish(candidate, self.config, self.helpers)
    }

    pub fn load_model(&mut self, bytes: &[u8]) -> Result<serde_json::Value, String> {
        let mut candidate = self.inputs.clone();
        let receipt = candidate.load_model(bytes)?;
        self.publish(candidate, self.config, self.helpers)?;
        Ok(receipt)
    }

    pub fn select_scene(&mut self, scene: &str) -> Result<(), String> {
        let mut candidate = self.inputs.clone();
        candidate.select_scene(scene)?;
        self.publish(candidate, self.config, self.helpers)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn set_comparison(&mut self, enabled: bool) -> Result<(), String> {
        let mut candidate = self.inputs.clone();
        candidate.comparison(enabled);
        self.publish(candidate, self.config, self.helpers)
    }
    #[cfg(target_arch = "wasm32")]
    pub fn material_report(&self) -> serde_json::Value {
        self.inputs.material_report()
    }

    pub fn studio_ready(&self) -> bool {
        self.renderer.scene_snapshot().environment.mode
            != xor_render::canvas_scene::EnvironmentMode::HdrIbl
            || environment_ready::hdr_ready(&self.renderer.diagnostics().environment)
    }

    /// 仅冷准备未就绪时等待原队列；让下一帧消费真实完成状态，热帧保持异步提交。
    #[cfg(target_arch = "wasm32")]
    pub async fn wait_for_preparation(&mut self) -> Result<(), String> {
        if !self.studio_ready() {
            self.context
                .wait_for_submitted_work()
                .await
                .map_err(|e| e.to_string())?;
            self.preparation_waits = self.preparation_waits.saturating_add(1);
        }
        Ok(())
    }

    /// 生产诊断保留recorded/Unavailable；不把未知、API墙钟或逻辑容量叫GPU帧时/VRAM。
    pub fn diagnostics_json(&self) -> Result<String, String> {
        #[cfg(target_arch = "wasm32")]
        let queue_waits = self.queue_waits;
        #[cfg(not(target_arch = "wasm32"))]
        let queue_waits = 0_u64;
        #[cfg(target_arch = "wasm32")]
        let preparation_waits = self.preparation_waits;
        #[cfg(not(target_arch = "wasm32"))]
        let preparation_waits = 0_u64;
        serde_json::to_string(&serde_json::json!({"schema":"xor-render-public-demo/1",
            "studio_ready":self.studio_ready(), "host_queue_waits":queue_waits,
            "preparation_queue_waits":preparation_waits,
            "model":self.inputs.model_diagnostics(), "frame":self.renderer.diagnostics()}))
        .map_err(|error| error.to_string())
    }

    fn publish(
        &mut self,
        mut inputs: studio::StudioInputs,
        config: Option<super::scene::SceneConfig>,
        helpers: [bool; 2],
    ) -> Result<(), String> {
        let mut scene = config.map_or_else(super::scene::scene, |config| config.scene());
        inputs.bind(&mut scene)?;
        helpers::append(&mut scene, helpers)?;
        self.renderer.set_assets(&inputs.assets);
        self.renderer.set_scene(&scene);
        self.renderer
            .set_display_style(config.map_or(CanvasDisplayStyle::Shaded, |config| config.style));
        self.inputs = inputs;
        self.config = config;
        self.helpers = helpers;
        Ok(())
    }
}
