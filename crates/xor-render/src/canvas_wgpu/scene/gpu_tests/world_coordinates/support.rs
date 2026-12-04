//! 同一公开世界入口与原局部入口；资产与实际配置相同，不替换内部附件。
use super::*;

pub(super) struct Pending {
    pub(super) encoded: surface::Encoded,
    hdr: wgpu::Texture,
}
pub(super) struct Capture {
    pub(super) frame: surface::CapturedFrame,
    pub(super) hdr: Vec<u8>,
}

pub(super) fn at(origin: [f64; 3], local: [f32; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| origin[axis] + f64::from(local[axis]))
}

/// 夹具点是手写二进制精确值，构建真实f64源；不以已损失的世界f32伪装精度恢复。
pub(super) fn world(scene: &CanvasSceneSnapshot, origin: [f64; 3]) -> CanvasWorldSceneSnapshot {
    CanvasWorldSceneSnapshot {
        terrain_bindings: Vec::new(),
        particle_emitters: Vec::new(),
        objects: scene
            .objects
            .iter()
            .map(|object| {
                object.clone().with_coordinates(
                    at(origin, object.position),
                    object.pick_path.iter().map(|p| at(origin, *p)).collect(),
                )
            })
            .collect(),
        lights: scene
            .lights
            .iter()
            .map(|light| light.clone().with_position(at(origin, light.position)))
            .collect(),
        camera: scene.camera.map(|camera| {
            camera.with_coordinates(
                at(origin, camera.position),
                camera.target.map(|p| at(origin, p)),
            )
        }),
        environment: scene.environment.clone(),
        hlod_groups: scene.hlod_groups.clone(),
        reflection_probes: scene
            .reflection_probes
            .iter()
            .map(|p| p.clone().with_position(at(origin, p.position)))
            .collect(),
    }
}

pub(super) fn requests(scene: &CanvasSceneSnapshot) -> Vec<RenderCanvasRequest> {
    let mut requests = surface::fixture::requests(surface::ALL);
    for (index, request) in requests.iter_mut().enumerate() {
        let mut camera = scene.camera.unwrap();
        if index == 1 {
            camera.position[0] += 0.25;
            camera.position[1] += 0.125;
        }
        request.view_camera = Some(RenderViewCamera {
            camera,
            cut_revision: 1,
            visibility_distance: CanvasVisibilityDistance::Disabled,
        });
    }
    requests
}

pub(super) fn world_requests(
    requests: &[RenderCanvasRequest],
    origin: [f64; 3],
) -> Vec<RenderCanvasRequest<f64>> {
    requests
        .iter()
        .map(|request| RenderCanvasRequest {
            id: request.id.clone(),
            rect: request.rect,
            profile: request.profile,
            clear_color: request.clear_color,
            auxiliary_outputs: request.auxiliary_outputs,
            view_camera: request.view_camera.map(|view| RenderViewCamera {
                camera: view.camera.with_coordinates(
                    at(origin, view.camera.position),
                    view.camera.target.map(|p| at(origin, p)),
                ),
                cut_revision: view.cut_revision,
                visibility_distance: view.visibility_distance,
            }),
        })
        .collect()
}

pub(super) fn config(samples: SceneMsaaMode, route: u32) -> ProductionRendererConfig {
    ProductionRendererConfig {
        scene_msaa: samples,
        gpu_visibility: route > 0,
        gpu_spatial_visibility: route == 2,
        gpu_mesh_lod: route == 3,
        gpu_multi_draw: route >= 2,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer
}

pub(super) fn encode_world(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    requests: &[RenderCanvasRequest<f64>],
    extent: [u32; 2],
) -> Result<Pending, crate::canvas_wgpu::CanvasRenderError> {
    let device = context.device();
    let output = super::super::target_budget::support::texture(device, FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut consumer = surface::Consumer::default();
    renderer.render_world_with_context_and_outputs(
        context,
        WgpuCanvasTarget {
            device,
            queue: context.queue(),
            encoder: &mut encoder,
            color_view: &view,
            resolve_target: None,
            format: FORMAT,
            width: extent[0],
            height: extent[1],
            sample_count: 1,
        },
        requests,
        &mut consumer,
    )?;
    Ok(attach_hdr(
        renderer,
        context,
        surface::Encoded {
            encoder,
            output,
            consumer,
        },
        extent,
    ))
}

pub(super) fn encode_local(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    requests: &[RenderCanvasRequest],
) -> Pending {
    let encoded = surface::encode(renderer, context, surface::EXTENT, requests).unwrap();
    attach_hdr(renderer, context, encoded, surface::EXTENT)
}
fn attach_hdr(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    mut encoded: surface::Encoded,
    extent: [u32; 2],
) -> Pending {
    let source = &renderer.scene.targets.as_ref().unwrap().hdr;
    let hdr = super::super::target_budget::probe::draw(
        context.device(),
        &mut encoded.encoder,
        source,
        extent,
        false,
    );
    Pending { encoded, hdr }
}
pub(super) fn submit(pending: Pending, context: &Arc<xor_gpu::GpuContext>, label: &str) -> Capture {
    let frame = surface::submit(pending.encoded, context, label);
    let hdr = super::super::target_budget::support::read(
        &pending.hdr,
        8,
        context.device(),
        context.queue(),
    );
    super::super::image::save(label, "rgba16f", &hdr);
    assert!(
        hdr.as_chunks::<2>()
            .0
            .iter()
            .all(|p| u16::from_le_bytes(*p) & 0x7c00 != 0x7c00),
        "实际HDR必须有限"
    );
    assert!(
        hdr.as_chunks::<8>()
            .0
            .iter()
            .any(|p| p[..6].iter().any(|b| *b != 0)),
        "实际HDR RGB必须非零"
    );
    Capture { frame, hdr }
}
