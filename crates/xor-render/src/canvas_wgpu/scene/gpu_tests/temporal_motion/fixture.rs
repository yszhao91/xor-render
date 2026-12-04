//! 同源生产资产与真实Device；不提高设备限额或用假previous填充Shader。
use super::*;
use xor_gpu::GpuContext;

pub(super) fn scene() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    super::super::shared_surface::fixture::scene_assets()
}
pub(super) fn attributes_context() -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = xor_gpu::GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        display: None,
    });
    let context = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |_| wgpu::DeviceDescriptor {
            // 四表不足四槽时真实走Attributes，但两独立motion Storage仍实际获准。
            required_limits: wgpu::Limits {
                max_storage_buffers_per_shader_stage: 2,
                ..Default::default()
            },
            ..Default::default()
        },
    ))
    .unwrap();
    assert!(context
        .downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::VERTEX_STORAGE));
    context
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
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
pub(super) fn requests() -> Vec<RenderCanvasRequest> {
    let (scene, _) = scene();
    let orthographic = scene.camera.unwrap();
    let perspective = CanvasSceneCamera {
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 50.0,
            near: 0.1,
            far: 10.0,
        },
        ..orthographic
    };
    [orthographic, perspective]
        .into_iter()
        .enumerate()
        .map(|(index, camera)| RenderCanvasRequest {
            auxiliary_outputs: OUTPUTS,
            view_camera: Some(RenderViewCamera {
                camera,
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
            id: format!("motion-{index}"),
            // 第二视图原48宽真实裁剪至32宽，必须复用actual crop VP的局部UV。
            rect: PhysicalCanvasRect::new(
                index as u32 * (EXTENT[0] / 2),
                0,
                EXTENT[0] / 2 + if index == 0 { 0 } else { 16 },
                EXTENT[1],
            ),
            profile: RenderCanvasProfile::Game,
            clear_color: [0.0, 0.0, 0.0, 1.0],
        })
        .collect()
}
pub(super) fn translate(renderer: &mut WgpuCanvasRenderer, delta: [f32; 3]) {
    let revision = renderer.scene_revision();
    let updates = renderer
        .scene_snapshot
        .objects
        .iter()
        .map(|object| CanvasInstanceUpdate {
            object_id: object.id.clone(),
            position: Some(std::array::from_fn(|i| object.position[i] + delta[i])),
            ..Default::default()
        })
        .collect();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates,
        })
        .unwrap();
}
pub(super) fn translate_cameras(requests: &mut [RenderCanvasRequest], delta: [f32; 3]) {
    for request in requests {
        let view = request.view_camera.as_mut().unwrap();
        for (i, offset) in delta.into_iter().enumerate() {
            view.camera.position[i] += offset;
            if let Some(target) = &mut view.camera.target {
                target[i] += offset;
            }
        }
    }
}
pub(super) fn reference(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> capture::Capture {
    let mut renderer = renderer(context, scene, assets, config(samples, 0));
    let requests: Vec<_> = requests
        .iter()
        .cloned()
        .map(|mut request| {
            request.auxiliary_outputs.motion_vectors = false;
            request
        })
        .collect();
    capture::submit(
        capture::encode(&mut renderer, context, &requests).unwrap(),
        context,
        label,
    )
}
