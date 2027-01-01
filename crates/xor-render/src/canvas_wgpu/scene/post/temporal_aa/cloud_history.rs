//! 时序云仅扩展追踪入口。合成和月面仍使用原绑定，完整积分无需历史采样器。
use super::super::super::temporal::{cloud_reconstruction, TemporalColorBindingsSnapshot};
use std::num::NonZeroU64;

pub(super) fn trace_source(mut source: String) -> String {
    if !cloud_reconstruction() {
        return source;
    }
    let (abi, _) = include_str!("input.wgsl")
        .split_once("@group(0)")
        .expect("时序视图 ABI");
    source.push_str(abi);
    source.push_str(include_str!("cloud_history.wgsl"));
    let marker = "    let cloud=weather_cloud_transport";
    assert!(source.contains(marker));
    source.replacen(marker, &format!(
        "    let previous=cloud_history_sample(sky_world_direction(input),input.position.xy);\n    if previous.a>=0.0 {{return previous;}}\n{marker}"
    ),1)
}

pub(super) fn layout(
    device: &wgpu::Device,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> Option<wgpu::BindGroupLayout> {
    if !cloud_reconstruction() {
        return None;
    }
    let mut inputs = entries.to_vec();
    inputs.push(wgpu::BindGroupLayoutEntry {
        binding: 2,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(256),
        },
        count: None,
    });
    Some(
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor previous cloud transport"),
            entries: &inputs,
        }),
    )
}

pub(super) fn bind(
    device: &wgpu::Device,
    layout: Option<&wgpu::BindGroupLayout>,
    sampler: &wgpu::Sampler,
    color: &TemporalColorBindingsSnapshot,
) -> Option<wgpu::BindGroup> {
    // 单视图输出槽由当前视图计划确定，不能假设逻辑编号为零。
    let previous = color.previous_cloud()?;
    Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Xor submitted cloud input"),
        layout: layout.expect("时序云资源和着色器必须同时准入"),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(previous),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: color.late_uniform(),
                    offset: u64::from(color.view_offset(color.cloud_slot)),
                    size: NonZeroU64::new(256),
                }),
            },
        ],
    }))
}
