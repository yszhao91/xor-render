//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn timestamp_query_feature_is_requested_only_when_supported() {
    let timestamp_features =
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    assert_eq!(
        requested_device_features(timestamp_features),
        timestamp_features
    );
    assert_eq!(
        requested_device_features(wgpu::Features::TIMESTAMP_QUERY),
        wgpu::Features::empty()
    );
    assert_eq!(
        requested_device_features(wgpu::Features::empty()),
        wgpu::Features::empty()
    );
}

#[test]
fn test_wgpu_device_creation() {
    let device = WgpuRenderDevice::new();
    assert_eq!(device.name(), "wgpu");
    assert!(device.device().is_none());
    assert!(device.queue().is_none());
}

#[test]
fn test_wgpu_device_default() {
    let device = WgpuRenderDevice::default();
    assert_eq!(device.name(), "wgpu");
}

#[test]
fn test_wgpu_device_initialize_without_window() {
    let mut device = WgpuRenderDevice::new();
    let result = device.initialize();
    assert!(result.is_err());
}

#[test]
fn test_wgpu_device_accessors() {
    let device = WgpuRenderDevice::new();
    assert!(device.device().is_none());
    assert!(device.queue().is_none());
    assert!(device.surface().is_none());
    assert!(device.current_view().is_none());
    assert!(device.surface_config().is_none());
    assert!(device.adapter_info().is_none());
}

#[test]
fn test_wgpu_device_resize_without_surface() {
    let mut device = WgpuRenderDevice::new();
    let result = device.resize(800, 600);
    assert!(result.is_ok()); // 应该优雅地处理没有 surface 的情况
}

#[test]
fn test_wgpu_device_begin_frame_without_surface() {
    let mut device = WgpuRenderDevice::new();
    let result = device.begin_frame();
    assert!(result.is_err()); // 没有 surface 应该返回错误
}

#[test]
fn test_wgpu_device_end_frame_without_texture() {
    let mut device = WgpuRenderDevice::new();
    let result = device.end_frame();
    assert!(result.is_ok()); // 没有 texture 应该优雅地处理
}

#[test]
fn test_wgpu_device_create_command_encoder_without_device() {
    let device = WgpuRenderDevice::new();
    let encoder = device.create_command_encoder();
    assert!(encoder.is_none());
}
