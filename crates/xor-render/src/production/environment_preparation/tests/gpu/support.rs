//! 独立测试组合根创建真实设备/已有JobSystem；所有渲染仍调用原公共facade。
use super::*;
use crate::{
    canvas_scene::{
        CanvasDisplayStyle, CanvasProjection, CanvasSceneCamera, CanvasSceneObject,
        CanvasSceneShape, CanvasSceneSnapshot,
    },
    production::{ProductionRendererConfig, ShadowQuality},
};
use std::{fs::OpenOptions, io::Write, path::PathBuf};

pub(super) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub(super) fn device() -> (wgpu::Device, wgpu::Queue) {
    let backends = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("dx12") => wgpu::Backends::DX12,
        Ok("vulkan") => wgpu::Backends::VULKAN,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("本GPU专项没有真实适配器不得静默skip");
    eprintln!(
        "E40 actualDevice={} API={:?}",
        adapter.get_info().name,
        adapter.get_info().backend
    );
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        ..Default::default()
    }))
    .expect("实际设备创建失败")
}
pub(super) fn renderer(
    device: &wgpu::Device,
    policy: EnvironmentUpdatePolicy,
) -> WgpuCanvasRenderer {
    let mut config = ProductionRendererConfig {
        environment_update_policy: policy,
        gpu_visibility: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        ..Default::default()
    };
    config.bloom.enabled = false;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    let mut object = CanvasSceneObject::new("ibl-cube", CanvasSceneShape::Cube);
    object.cast_shadows = false;
    object.material.inline_surface.base_color = [0.6, 0.4, 0.2, 1.0];
    object.material.inline_surface.metallic = 0.25;
    object.material.inline_surface.roughness = 0.5;
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        lights: Vec::new(),
        camera: Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
            position: [0.0, 0.0, 3.0],
            rotation_degrees: [0.0; 3],
            target: Some([0.0; 3]),
            up: None,
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.0,
                near: 0.1,
                far: 10.0,
            },
        }),
        ..Default::default()
    };
    renderer.set_scene(&scene);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer
}
pub(super) fn input(asset: &RenderEnvironmentAsset) -> CanvasSceneEnvironment {
    CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(asset.asset_key().clone()),
        ..Default::default()
    }
}
pub(super) fn save(label: &str, extension: &str, bytes: &[u8]) {
    let Some(directory) = std::env::var_os("XOR_RENDER_EVIDENCE_DIR") else {
        return;
    };
    let backend = std::env::var("XOR_RENDER_TEST_BACKEND").expect("正式证据必须标明实际API");
    let path = PathBuf::from(directory).join(format!("{backend}-{label}.{extension}"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .unwrap()
        .write_all(bytes)
        .unwrap();
}
pub(super) fn report(label: &str, value: serde_json::Value) {
    save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
    eprintln!("E40 {label} {value}");
}
