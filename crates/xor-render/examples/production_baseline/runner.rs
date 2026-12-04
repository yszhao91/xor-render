//! 真实生产Canvas基线的轻量装配；导入、设备、采样分别由独立leaf负责。
use super::{arguments::Arguments, environment, fixtures, output};
use serde_json::Value;
use std::time::Instant;
use xor_render::{
    canvas_wgpu::WgpuCanvasRenderer,
    production::{ProductionRendererConfig, ShadowQuality},
};
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
#[path = "depth_lights.rs"]
mod depth_lights;
#[path = "runner/device.rs"]
mod device;
#[path = "runner/sampling.rs"]
pub(super) mod sampling;
#[path = "runner/views.rs"]
mod views;
pub(super) fn run(args: Arguments) -> Result<Value, String> {
    let started = Instant::now();
    let prepared_environment = environment::prepare(&args)?;
    let (device, queue, adapter) = device::acquire(&args)?;
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            shadow_quality: if args.local_lights > 0 {
                ShadowQuality::Disabled
            } else {
                ShadowQuality::Low
            },
            gpu_local_light_depth: args.light_depth,
            gpu_local_light_directory: args.light_directory,
            default_directional_light_when_empty: args.local_lights == 0,
            gpu_visibility: !args.direct_visibility,
            gpu_spatial_visibility: args.spatial_visibility,
            gpu_scatter_uploads: args.scatter_uploads,
            ..Default::default()
        },
    );
    renderer.set_display_style(match args.display_style.as_str() {
        "shaded" => xor_render::canvas_scene::CanvasDisplayStyle::Shaded,
        "wireframe" => xor_render::canvas_scene::CanvasDisplayStyle::Wireframe,
        _ => xor_render::canvas_scene::CanvasDisplayStyle::ShadedEdges,
    });
    let mut scene = fixtures::scene(args.instances, args.material_variants, args.visible_percent);
    if args.local_lights > 0 {
        depth_lights::configure(&mut scene, &args);
    }
    let mut assets = fixtures::assets();
    prepared_environment.apply(&mut scene, &mut assets);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    let [width, height] = args.extent();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("baseline output"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let requests = views::requests(&args);
    let samples = sampling::run(sampling::SamplingContext {
        args: &args,
        renderer: &mut renderer,
        device: &device,
        queue: &queue,
        view: &view,
        requests: &requests,
        scene: &mut scene,
        assets: &mut assets,
        started,
    })?;
    Ok(output::report(
        &args,
        adapter,
        samples,
        prepared_environment.report,
    ))
}
