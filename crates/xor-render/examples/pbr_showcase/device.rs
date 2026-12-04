//! 展示宿主的实际硬件设备域；请求能力与原生产展示合同一致。
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};
pub(super) fn acquire(backend: wgpu::Backends) -> Result<Arc<GpuContext>, String> {
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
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
            force_fallback_adapter: false,
            compatible_surface: None,
        },
        |adapter| {
            let available = adapter.features();
            let mut requested = wgpu::Features::empty();
            for bundle in [
                wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
                wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE,
                wgpu::Features::TEXTURE_COMPRESSION_BC,
            ] {
                if available.contains(bundle) {
                    requested |= bundle;
                }
            }
            // Visible+TAA实际VS最多8个Storage；只请求真实Adapter提供的数额。
            // 更低设备由原renderer准入明确拒绝，不提升Adapter限制或静默关闭TAA。
            let limits = wgpu::Limits {
                // 最高实际材质族叠加双统计/玻璃/Sheen/AO与局部影；弱设备由原准入拒绝。
                max_sampled_textures_per_shader_stage: adapter
                    .limits()
                    .max_sampled_textures_per_shader_stage
                    .min(32),
                max_samplers_per_shader_stage: adapter
                    .limits()
                    .max_samplers_per_shader_stage
                    .min(18),
                max_uniform_buffers_per_shader_stage: adapter
                    .limits()
                    .max_uniform_buffers_per_shader_stage
                    .min(12),
                max_bind_groups: adapter.limits().max_bind_groups.min(4),
                max_dynamic_uniform_buffers_per_pipeline_layout: adapter
                    .limits()
                    .max_dynamic_uniform_buffers_per_pipeline_layout
                    .min(5),
                max_storage_buffers_per_shader_stage: adapter
                    .limits()
                    .max_storage_buffers_per_shader_stage
                    .min(8),
                ..Default::default()
            };
            wgpu::DeviceDescriptor {
                label: Some("PBR展示同源生产Device"),
                required_features: requested,
                required_limits: limits,
                ..Default::default()
            }
        },
    ))
    .map_err(|e| e.to_string())?;
    if context.adapter().get_info().device_type == wgpu::DeviceType::Cpu {
        return Err("PBR展示要求实际硬件GPU，拒绝软件替代设备".into());
    }
    Ok(context)
}
