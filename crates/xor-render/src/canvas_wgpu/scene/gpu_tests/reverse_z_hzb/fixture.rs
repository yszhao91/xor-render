//! 同一实际Device低dispatch轴强制真实条带；公开renderer入口驱动M1，不手调producer。
use super::*;

pub(super) const EXTENT: [u32; 2] = [37, 23];

pub(super) fn context() -> Arc<GpuContext> {
    let backends = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Ok("dx12") => wgpu::Backends::DX12,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = xor_gpu::GpuInstance::new(wgpu::InstanceDescriptor {
        backends,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
    });
    pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        |_| wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                max_storage_buffers_per_shader_stage: 8,
                max_compute_workgroups_per_dimension: 1,
                ..Default::default()
            },
            ..Default::default()
        },
    ))
    .expect("真实M1必须在获准Storage Device执行，不能缺设备即跳过")
}

pub(super) fn inputs() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = super::super::shared_surface::fixture::scene_assets();
    scene.environment.mode = EnvironmentMode::Disabled;
    // 保留真实Mask/Blend用于证明M1只选Opaque；两个Opaque平面独立距离产生nearest种子。
    scene.objects[1].position[2] = 0.0;
    scene.objects[2].position[2] = -1.0;
    scene.objects[0].position[2] = 0.5;
    scene.objects[3].position[2] = 0.75;
    (scene, assets)
}

pub(super) fn renderer(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_occlusion_producer: true,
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
    let mut renderer = WgpuCanvasRenderer::try_with_context(ctx, FORMAT, 1, config).unwrap();
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn requests() -> Vec<RenderCanvasRequest> {
    [[1, 2, 17, 11], [20, 3, 15, 17]]
        .into_iter()
        .enumerate()
        .map(|(slot, rect)| {
            let camera = CanvasSceneCamera {
                position: [0.0, 0.0, 3.0],
                rotation_degrees: [0.0; 3],
                target: Some([0.0; 3]),
                up: Some([0.0, 1.0, 0.0]),
                cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
                projection: if slot == 0 {
                    CanvasProjection::Perspective {
                        vertical_fov_degrees: 55.0,
                        near: 0.1,
                        far: 10.0,
                    }
                } else {
                    CanvasProjection::Orthographic {
                        vertical_size: 2.8,
                        near: 0.1,
                        far: 10.0,
                    }
                },
            };
            RenderCanvasRequest {
                auxiliary_outputs: CanvasAuxiliaryOutputs::NONE,
                view_camera: Some(RenderViewCamera {
                    camera,
                    cut_revision: 0,
                    visibility_distance: Default::default(),
                }),
                id: format!("reverse-m1-{slot}"),
                rect: PhysicalCanvasRect::new(rect[0], rect[1], rect[2], rect[3]),
                profile: RenderCanvasProfile::Game,
                clear_color: [0.0, 0.0, 0.0, 1.0],
            }
        })
        .collect()
}

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    extent: [u32; 2],
    requests: &[RenderCanvasRequest],
) -> Capture {
    encode(renderer, ctx, extent, requests, 1, true, true)
        .unwrap()
        .submit(ctx)
}
