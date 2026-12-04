//! 使用原工厂共同帧和主图；测试不伪造previous、Device额度或GPU资源费用。
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest},
    canvas_scene::{
        CanvasDisplayStyle, CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape,
        CanvasSceneSnapshot,
    },
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasRenderer},
    production::{ProductionRendererConfig, ShadowQuality, TemporalAaMode},
};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuFrameEncoder};
pub(super) const EXTENT: [u32; 2] = [64, 48];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub(super) fn context() -> Arc<GpuContext> {
    let backends = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("dx12") => wgpu::Backends::DX12,
        Ok("vulkan") => wgpu::Backends::VULKAN,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = xor_gpu::GpuInstance::new(wgpu::InstanceDescriptor {
        backends,
        flags: Default::default(),
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        display: None,
    });
    pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions::default(),
        |adapter| {
            let limits = adapter.limits();
            assert!(limits.max_color_attachments >= 5, "真实TAA设备门");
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
    .unwrap()
}
pub(super) fn renderer(context: &Arc<GpuContext>) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        temporal_aa: TemporalAaMode::Taa,
        gpu_visibility: true,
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
    let mut object = CanvasSceneObject::new("diagnostic-real-object", CanvasSceneShape::Cube);
    object.material.inline_surface.emissive_color = [0.5, 0.2, 0.1];
    object.material.inline_surface.emissive_strength = 1.0;
    renderer.set_scene(&CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    });
    renderer
}
pub(super) struct Pending {
    pub frame: GpuFrameEncoder,
    _output: wgpu::Texture,
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    render: bool,
) -> Pending {
    let output = super::super::target_budget::support::texture(context.device(), FORMAT, EXTENT);
    let view = output.create_view(&Default::default());
    let requests = [RenderCanvasRequest {
        id: "diagnostic-view".into(),
        profile: RenderCanvasProfile::Game,
        rect: PhysicalCanvasRect::new(0, 0, EXTENT[0], EXTENT[1]),
        view_camera: None,
        auxiliary_outputs: Default::default(),
        clear_color: [0.0, 0.0, 0.0, 1.0],
    }];
    let mut frame = context.create_frame_encoder(Some("E71真实观察帧"));
    renderer
        .render_frame(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: EXTENT[0],
                height: EXTENT[1],
                sample_count: 1,
            },
            if render { &requests } else { &[] },
        )
        .unwrap();
    Pending {
        frame,
        _output: output,
    }
}
pub(super) fn submit(pending: Pending, context: &Arc<GpuContext>) -> u64 {
    let receipt = context.submit_frame(pending.frame.finish()).unwrap();
    super::super::target_budget::support::wait(context.device());
    receipt.sequence()
}
pub(super) fn settle(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    drop(renderer.upload_pool.begin(context.device()).unwrap());
}
