//! 两个平台只适配目标附件；场景、创建、异步校验和共享帧提交完全相同。
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};
use xor_render::{
    canvas_scene::CanvasDisplayStyle,
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasRenderer},
    production::ProductionRendererConfig,
};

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
    #[cfg(target_arch = "wasm32")]
    config: Option<super::scene::SceneConfig>,
}

impl Demo {
    pub async fn new(
        context: Arc<GpuContext>,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        let mut renderer = WgpuCanvasRenderer::try_with_context_async(
            &context,
            format,
            1,
            ProductionRendererConfig::default(),
        )
        .await
        .map_err(|error| error.to_string())?;
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        renderer.replace_scene(super::scene::scene());
        Ok(Self {
            context,
            renderer,
            format,
            #[cfg(target_arch = "wasm32")]
            config: None,
        })
    }

    /// Web 参数更新复用已有设备、renderer 和几何缓存；相机改变只写入下一帧请求。
    #[cfg(target_arch = "wasm32")]
    pub fn configure(&mut self, config: super::scene::SceneConfig) {
        self.renderer.set_scene(&config.scene());
        self.renderer.set_display_style(config.style);
        self.config = Some(config);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn draw(
        &mut self,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        self.draw_with(target, width, height, |_| Ok(())).await
    }

    /// 末尾闭包同步追加呈现拷贝；所有异步资源准备结束后才获取浏览器临时画布纹理。
    pub async fn draw_with<T>(
        &mut self,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        finish: impl FnOnce(&mut xor_gpu::GpuFrameEncoder) -> Result<T, String>,
    ) -> Result<T, String> {
        #[cfg(not(target_arch = "wasm32"))]
        let request = super::scene::request(width, height);
        #[cfg(target_arch = "wasm32")]
        let request = self.config.map_or_else(
            || super::scene::request(width, height),
            |config| config.request(width, height),
        );
        let mut frame = self
            .context
            .create_frame_encoder(Some("Xor public demo frame"));
        self.renderer
            .render_frame_async(
                &mut frame,
                WgpuCanvasAttachments {
                    color_view: target,
                    resolve_target: None,
                    format: self.format,
                    width,
                    height,
                    sample_count: 1,
                },
                &[request],
            )
            .await
            .map_err(|error| error.to_string())?;
        let output = finish(&mut frame)?;
        // 错误或取消路径整帧自动丢弃，不会提交部分候选。
        self.context
            .submit_frame(frame.finish())
            .map_err(|error| error.to_string())?;
        Ok(output)
    }
}
