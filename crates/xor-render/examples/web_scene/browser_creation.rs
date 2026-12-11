//! 持久Surface创建及质量装配；原AA入口和比较入口共用唯一创建路径。
use super::*;
pub(super) async fn create(
    canvas: HtmlCanvasElement,
    config: xor_render::production::ProductionRendererConfig,
) -> Result<BrowserScene, JsValue> {
    let instance = super::super::host::instance();
    let surface = instance
        .instance()
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(js)?;
    let context = super::super::host::context(instance, Some(&surface))
        .await
        .map_err(js)?;
    let caps = surface.get_capabilities(context.adapter());
    let format = caps
        .formats
        .iter()
        .copied()
        .find(wgpu::TextureFormat::is_srgb)
        .or_else(|| caps.formats.first().copied())
        .ok_or_else(|| js("没有可呈现的颜色格式"))?;
    let alpha_mode = caps
        .alpha_modes
        .first()
        .copied()
        .ok_or_else(|| js("没有可呈现的透明模式"))?;
    // Web Canvas 使用 Unorm 存储，显式 sRGB 视图与原生示例保持同一线性色彩输出。
    let render_format = format.add_srgb_suffix();
    let scope = xor_gpu::GpuErrorScope::begin(context.device());
    let blit = xor_gpu::GpuTextureBlit::new(context.device(), render_format);
    scope.finish().await.map_err(js)?;
    let demo = super::super::host::Demo::new(context, render_format, config)
        .await
        .map_err(js)?;
    Ok(BrowserScene {
        demo,
        surface,
        render_format,
        target: None,
        blit,
        configured: false,
        config: wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: 640,
            height: 360,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: (render_format != format)
                .then_some(render_format)
                .into_iter()
                .collect(),
            desired_maximum_frame_latency: 2,
        },
    })
}
