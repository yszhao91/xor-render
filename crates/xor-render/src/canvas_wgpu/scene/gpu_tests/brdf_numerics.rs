//! 实际Compute执行生产BRDF，与独立f64方程逐项对照。
use super::*;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Case {
    pub normal: [f32; 4],
    pub view: [f32; 4],
    pub light: [f32; 4],
    pub base: [f32; 4],
    pub radiance: [f32; 4],
}

/// 数值探针借用完整生产类型/光学合同，不能继续拼接扩展前的旧BRDF签名。
fn probe_source() -> String {
    [
        include_str!("../shaders/material_parameters.wgsl"),
        include_str!("../shaders/specular_parameters.wgsl"),
        include_str!("../shaders/brdf.wgsl"),
        include_str!("brdf_probe.wgsl"),
    ]
    .join("\n")
}

#[test]
fn numerical_probe_tracks_the_actual_production_brdf_contract() {
    let source = probe_source();
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
#[ignore = "真实GPU：生产GGX/相关Smith/Schlick及RGB，独立f64低粗糙度/掠射对照"]
fn production_brdf_matches_independent_double_precision_equations() {
    let (device, queue) = device(false);
    let cases = super::brdf_reference::cases();
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("BRDF numerical input"),
        contents: bytemuck::cast_slice(&cases),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("BRDF numerical output"),
        size: cases.len() as u64 * 32,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("production BRDF numerical probe"),
        source: wgpu::ShaderSource::Wgsl(probe_source().into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("BRDF actual compute"),
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("BRDF probe bindings"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups((cases.len() as u32).div_ceil(64), 1, 1);
    }
    queue.submit([encoder.finish()]);
    let raw = super::visibility::read_buffer(&device, &queue, &output, 0, cases.len() as u64 * 32);
    super::image::save(
        "brdf-numerical-cases",
        "binary",
        bytemuck::cast_slice(&cases),
    );
    super::image::save(
        "brdf-numerical-output",
        "binary",
        bytemuck::cast_slice(&raw),
    );
    let mut worst = 0.0_f64;
    for (index, (case, actual)) in cases.iter().zip(raw.as_chunks::<8>().0).enumerate() {
        let reference = super::brdf_reference::reference(case);
        for axis in 0..8 {
            let value = f64::from(f32::from_bits(actual[axis]));
            assert!(
                value.is_finite() && value >= 0.0,
                "case={index} term={axis}: {value}"
            );
            let relative = (value - reference[axis]).abs() / reference[axis].abs().max(1.0e-8);
            worst = worst.max(relative);
            assert!(
                relative < 0.0002,
                "case={index} term={axis} actual={value} reference={} relative={relative}",
                reference[axis]
            );
        }
    }
    let peak = f32::from_bits(raw[0]);
    assert!(peak > 124_000.0, "低粗糙度完整f32高光峰不能被旧分母夹断");
    for pair in raw[129 * 8..].as_chunks::<16>().0 {
        assert_eq!(
            &pair[4..7],
            &pair[12..15],
            "原颜色和独立物理反射率边界必须实际GPU一致"
        );
        assert!(
            pair[4..7].iter().any(|word| f32::from_bits(*word) > 1.0),
            "反射率限制不能截断HDR辐射亮度"
        );
    }
    eprintln!(
        "BRDF cases={} terms=8 max_relative={worst} peak={peak}",
        cases.len()
    );
}
