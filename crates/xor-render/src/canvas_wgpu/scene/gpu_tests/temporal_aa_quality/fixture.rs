//! 同实际Device构造；5MRT与格式gate由生产权威判定，不伪装Adapter能力。
use super::*;

pub(super) fn context() -> Arc<GpuContext> {
    let backends = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = xor_gpu::GpuInstance::new(wgpu::InstanceDescriptor {
        backends,
        flags: Default::default(),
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
        |adapter| {
            let limits = adapter.limits();
            assert!(limits.max_color_attachments >= 5, "真实TAA需要5MRT");
            wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    max_storage_buffers_per_shader_stage: limits
                        .max_storage_buffers_per_shader_stage
                        .min(8),
                    max_color_attachments: limits.max_color_attachments.min(8),
                    max_color_attachment_bytes_per_sample: limits
                        .max_color_attachment_bytes_per_sample,
                    ..wgpu::Limits::default().using_resolution(limits)
                },
                ..Default::default()
            }
        },
    ))
    .unwrap();
    assert!(context
        .downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::VERTEX_STORAGE));
    evidence::json(
        "e69-quality-device",
        serde_json::json!({
        "adapter":format!("{:?}", context.adapter().get_info()),
        "limits":format!("{:?}", context.device().limits()),
        "features":format!("{:?}", context.device().features()) }),
    );
    context
}

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    taa: bool,
) -> WgpuCanvasRenderer {
    renderer_mode(
        context,
        scene,
        assets,
        samples,
        if taa {
            TemporalAaMode::Taa
        } else {
            TemporalAaMode::Disabled
        },
    )
}
pub(super) fn renderer_mode(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    temporal_aa: TemporalAaMode,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        temporal_aa,
        scene_msaa: samples,
        gpu_visibility: false,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn requests(scale: u32, mixed_cad: bool) -> Vec<RenderCanvasRequest> {
    (0..2)
        .map(|index| {
            let camera = CanvasSceneCamera {
                cull_mask: CanvasLayerMask::from_bits(1 << index),
                position: [0.0, 0.0, 3.0],
                target: Some([0.0; 3]),
                up: Some([0.0, 1.0, 0.0]),
                rotation_degrees: [0.0; 3],
                projection: CanvasProjection::Orthographic {
                    vertical_size: 2.4,
                    near: 0.1,
                    far: 10.0,
                },
            };
            RenderCanvasRequest {
                id: format!("quality-{index}"),
                rect: PhysicalCanvasRect::new(
                    index * EXTENT[0] / 2 * scale,
                    0,
                    EXTENT[0] / 2 * scale,
                    EXTENT[1] * scale,
                ),
                profile: if index == 1 && mixed_cad {
                    RenderCanvasProfile::Cad
                } else {
                    RenderCanvasProfile::Game
                },
                view_camera: Some(RenderViewCamera {
                    camera,
                    cut_revision: 0,
                    visibility_distance: Default::default(),
                }),
                auxiliary_outputs: CanvasAuxiliaryOutputs {
                    depth: true,
                    normal_roughness: false,
                    object_id: true,
                    motion_vectors: true,
                },
                clear_color: [0.0, 0.0, 0.0, 1.0],
            }
        })
        .collect()
}

pub(super) fn move_object(renderer: &mut WgpuCanvasRenderer, id: &str, position: [f32; 3]) {
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: id.into(),
                position: Some(position),
                ..Default::default()
            }],
        })
        .unwrap();
}
