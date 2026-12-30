//! 真实适配器与生产帧执行支持；等待只用于专项测试。
pub(super) use crate::canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest};
pub(super) use crate::canvas_scene::{
    CanvasDisplayStyle, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
pub(super) use crate::canvas_wgpu::{WgpuCanvasRenderer, WgpuCanvasTarget};
pub(super) use crate::production::{ProductionPass, ProductionRendererConfig, ShadowQuality};
pub(super) use std::time::Duration;
pub(super) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub(in crate::canvas_wgpu::scene) fn device(timestamps: bool) -> (wgpu::Device, wgpu::Queue) {
    device_with_limits(timestamps, None)
}

pub(in crate::canvas_wgpu::scene) fn device_with_limits(
    timestamps: bool,
    limits: Option<wgpu::Limits>,
) -> (wgpu::Device, wgpu::Queue) {
    device_with_optional_features(timestamps, limits, wgpu::Features::empty())
}

/// 计时与流水线统计分别发命令，允许无硬件统计支持的后端明确报告未测。
pub(in crate::canvas_wgpu::scene) fn device_with_optional_features(
    timestamps: bool,
    limits: Option<wgpu::Limits>,
    optional: wgpu::Features,
) -> (wgpu::Device, wgpu::Queue) {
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
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("真实 GPU 验收需要可用适配器");
    let features = if timestamps {
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
    } else {
        wgpu::Features::empty()
    };
    assert!(
        adapter.features().contains(features),
        "目标设备必须支持本专项需要的查询能力"
    );
    eprintln!(
        "真实 GPU：{:?}，后端：{:?}",
        adapter.get_info().name,
        adapter.get_info().backend
    );
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features | (adapter.features() & optional),
        required_limits: limits.unwrap_or_default(),
        ..Default::default()
    }))
    .expect("真实设备创建失败")
}

pub(super) fn render_frame(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("production regression output"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer
        .render(
            WgpuCanvasTarget {
                device,
                queue,
                encoder: &mut encoder,
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                view_camera: None,
                id: "gpu-regression".into(),
                rect: PhysicalCanvasRect::new(0, 0, 64, 64),
                profile: RenderCanvasProfile::Scene3D,
                clear_color: [0.0, 0.0, 0.0, 1.0],
            }],
        )
        .unwrap();
    queue.submit([encoder.finish()]);
    // 等待只用于专项验证；生产计时器与渲染路径始终非阻塞。
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    texture
}
