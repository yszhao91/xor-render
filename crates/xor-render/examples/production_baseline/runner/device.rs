//! 请求实际硬件与时间戳限制；软件或缺查询能力不能生成测量报告。
use super::super::arguments::Arguments;
use serde_json::{json, Value};
pub(super) fn acquire(args: &Arguments) -> Result<(wgpu::Device, wgpu::Queue, Value), String> {
    let backends = match args.backend.as_str() {
        "dx12" => wgpu::Backends::DX12,
        "vulkan" => wgpu::Backends::VULKAN,
        _ => wgpu::Backends::PRIMARY,
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        display: None,
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| e.to_string())?;
    let info = adapter.get_info();
    if info.device_type == wgpu::DeviceType::Cpu {
        return Err("基线要求真实硬件 GPU".into());
    }
    let features =
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if !adapter.features().contains(features) {
        return Err("目标设备缺少逐 Pass 时间戳能力；不能生成完整基线".into());
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: features,
        required_limits: if args.instance_attributes {
            wgpu::Limits {
                max_storage_buffers_per_shader_stage: 0,
                ..Default::default()
            }
        } else {
            wgpu::Limits::default()
        },
        ..Default::default()
    }))
    .map_err(|e| e.to_string())?;
    let actual_limits = device.limits();
    let actual_features = device.features();
    Ok((
        device,
        queue,
        json!({"name":info.name,"backend":format!("{:?}",info.backend),"device_type":format!("{:?}",info.device_type),"driver":info.driver,"driver_info":info.driver_info,"vendor":info.vendor,"device":info.device,
            "actual_device_limits":format!("{actual_limits:?}"),
            "actual_device_features":format!("{actual_features:?}"),
            "environment_cooperative_workgroup_storage_bytes":actual_limits.max_compute_workgroup_storage_size,
            "environment_cooperative_dispatch_dimension":actual_limits.max_compute_workgroups_per_dimension,
            "limits_scope":"已请求Device，不是Adapter最大能力"}),
    ))
}
