//! 共享工厂与原数量票据；测试仅持两个真实ComputePipeline，不建新缓存管理器。
use super::*;
use crate::canvas_wgpu::scene::material_programs::{ProgramCapacityLease, ProgramCounter};
use xor_gpu::GpuContext;

pub(super) struct Program {
    pub pipeline: wgpu::ComputePipeline,
    pub _module: Arc<CompiledShaderModule>,
    pub _capacity: ProgramCapacityLease,
}

pub(super) use super::language_support::context;

pub(super) fn pipelines(
    context: &Arc<GpuContext>,
    program: &Arc<CompiledShaderModule>,
    entry: &str,
    counter: &ProgramCounter,
) -> [Arc<Program>; 2] {
    let device = context.device();
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut receipt = counter.reserve(0, 2, 2).unwrap();
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Module实际作者语言产物"),
        source: wgpu::ShaderSource::Wgsl(program.source().into()),
    });
    let programs = std::array::from_fn(|index| {
        Arc::new(Program {
            pipeline: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Module真实默认3或id7覆盖5"),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: if index == 0 { &[] } else { &[("7", 5.0)] },
                    ..Default::default()
                },
                cache: None,
            }),
            _module: Arc::clone(program),
            _capacity: receipt.split(1),
        })
    });
    drop(receipt);
    let error = pollster::block_on(validation.pop());
    assert!(error.is_none(), "真实Module PSO验证失败：{error:?}");
    programs
}
