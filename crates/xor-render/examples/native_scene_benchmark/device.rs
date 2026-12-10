//! 同一GpuContext Owner请求实际硬件；Low/High只作偏好，结果必须按真实Adapter解释。
use super::arguments::Arguments;
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};

pub(crate) fn acquire(args: &Arguments) -> Result<Arc<GpuContext>, String> {
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: if args.backend == "dx12" {
            wgpu::Backends::DX12
        } else {
            wgpu::Backends::VULKAN
        },
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let context = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions {
            power_preference: if args.power == "low" {
                wgpu::PowerPreference::LowPower
            } else {
                wgpu::PowerPreference::HighPerformance
            },
            force_fallback_adapter: false,
            compatible_surface: None,
        },
        |adapter| {
            let limits = adapter.limits();
            wgpu::DeviceDescriptor {
                label: Some("同网页九灯原生性能设备"),
                required_features: wgpu::Features::TIMESTAMP_QUERY
                    | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
                required_limits: wgpu::Limits {
                    max_sampled_textures_per_shader_stage: limits
                        .max_sampled_textures_per_shader_stage
                        .min(32),
                    max_samplers_per_shader_stage: limits.max_samplers_per_shader_stage.min(18),
                    max_uniform_buffers_per_shader_stage: limits
                        .max_uniform_buffers_per_shader_stage
                        .min(12),
                    max_dynamic_uniform_buffers_per_pipeline_layout: limits
                        .max_dynamic_uniform_buffers_per_pipeline_layout
                        .min(5),
                    ..Default::default()
                },
                ..Default::default()
            }
        },
    ))
    .map_err(|e| e.to_string())?;
    let info = context.adapter().get_info();
    if info.device_type == wgpu::DeviceType::Cpu {
        return Err("拒绝软件GPU替代原生硬件性能".into());
    }
    eprintln!("原生GPU：{info:?}；偏好={}（不冒充实际选择）", args.power);
    Ok(context)
}
