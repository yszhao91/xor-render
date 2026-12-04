//! 通过公开Context构造/渲染取得真实输出；不替换生产HDR、深度或MSAA纹理。
use super::*;
use crate::{
    canvas_scene::{CanvasGizmoMode, EnvironmentMode},
    production::RenderAssetSnapshot,
};

pub(in crate::canvas_wgpu::scene::gpu_tests) fn context() -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
    });
    let context = pollster::block_on(GpuContext::request(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |_| wgpu::DeviceDescriptor::default(),
    ))
    .expect("真实MSAA验收需要闭合工厂创建的实际Context");
    eprintln!("真实MSAA GPU：{:?}", context.adapter().get_info());
    context
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn config(
    mode: SceneMsaaMode,
    limit: u64,
) -> ProductionRendererConfig {
    ProductionRendererConfig {
        scene_msaa: mode,
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        target_budget_bytes: limit,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn triangle(
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::tangent_probe::fixture([1.0; 3], false, false, 1.0);
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.objects[0].material.inline_surface.unlit = true;
    scene.objects[0].material.inline_surface.base_color = [1.0; 4];
    (scene, assets)
}

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    config: ProductionRendererConfig,
    output_samples: u32,
) -> WgpuCanvasRenderer {
    let mut renderer =
        WgpuCanvasRenderer::try_with_context(context, FORMAT, output_samples, config)
            .expect("实际设备必须获准本专项请求的场景MSAA");
    let (scene, assets) = triangle();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    renderer
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn request(
    id: &str,
    rect: PhysicalCanvasRect,
    profile: RenderCanvasProfile,
) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: id.into(),
        rect,
        profile,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) struct Pending {
    pub(in crate::canvas_wgpu::scene::gpu_tests) output: wgpu::Texture,
    pub(in crate::canvas_wgpu::scene::gpu_tests) hdr: Option<wgpu::Texture>,
    pub(in crate::canvas_wgpu::scene::gpu_tests) encoder: wgpu::CommandEncoder,
}

pub(in crate::canvas_wgpu::scene::gpu_tests) struct Capture {
    pub(in crate::canvas_wgpu::scene::gpu_tests) output: Vec<u8>,
    pub(in crate::canvas_wgpu::scene::gpu_tests) hdr: Vec<u8>,
}

impl Pending {
    pub(in crate::canvas_wgpu::scene::gpu_tests) fn submit(
        self,
        context: &Arc<GpuContext>,
    ) -> Capture {
        let device = context.device();
        let queue = context.queue();
        queue.submit([self.encoder.finish()]);
        Capture {
            output: super::super::target_budget::support::read(&self.output, 4, device, queue),
            hdr: self.hdr.map_or_else(Vec::new, |hdr| {
                super::super::target_budget::support::read(&hdr, 8, device, queue)
            }),
        }
    }
}

/// raw Disabled reference与scoped生产模式共用宿主附件装配；不会借原输出4×冒充场景4×。
pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
    output_samples: u32,
    scoped: bool,
    read_hdr: bool,
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let device = context.device();
    let queue = context.queue();
    let output = super::super::target_budget::support::texture(device, FORMAT, extent);
    let resolved = output.create_view(&Default::default());
    let msaa = (output_samples > 1).then(|| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("MSAA专项宿主输出"),
                size: wgpu::Extent3d {
                    width: extent[0],
                    height: extent[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: output_samples,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    });
    let view = msaa.as_ref().unwrap_or(&resolved);
    let resolve_target = msaa.as_ref().map(|_| &resolved);
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("MSAA专项宿主既有UI颜色"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.2,
                        b: 0.3,
                        a: 0.25,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    let target = WgpuCanvasTarget {
        device,
        queue,
        encoder: &mut encoder,
        color_view: view,
        resolve_target,
        format: FORMAT,
        width: extent[0],
        height: extent[1],
        sample_count: output_samples,
    };
    if scoped {
        renderer.render_with_context(context, target, requests)?;
    } else {
        renderer.render(target, requests)?;
    }
    let hdr = if read_hdr {
        let targets = renderer.scene.targets.as_ref().expect("真实主图须创建附件");
        Some(super::super::target_budget::probe::draw(
            device,
            &mut encoder,
            &targets.hdr,
            extent,
            false,
        ))
    } else {
        None
    };
    Ok(Pending {
        output,
        hdr,
        encoder,
    })
}

pub(super) fn capture(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Capture {
    encode(renderer, context, [64, 64], requests, 1, true, true)
        .unwrap()
        .submit(context)
}

pub(super) fn save(
    name: &str,
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    capture: &Capture,
) {
    super::super::image::save(name, "rgba", &capture.output);
    if !capture.hdr.is_empty() {
        super::super::image::save(name, "rgba16f", &capture.hdr);
    }
    let facts = serde_json::json!({ "schema":"XOR_SCENE_MSAA_GPU_CONTRACT_V1", "status":"NEW_CONTRACT_NOT_PROFESSIONAL_ACCEPTANCE", "adapter":format!("{:?}", context.adapter().get_info()), "scene_samples":4, "resolve":"HdrForward automatic color resolve to single sample HDR", "diagnostics":renderer.diagnostics(), "alpha_to_coverage":"OPEN", "depth_id_resolve":"OPEN", "performance":"UNMEASURED", "native_product":"UNVERIFIED" });
    super::super::image::save(name, "json", &serde_json::to_vec_pretty(&facts).unwrap());
}
