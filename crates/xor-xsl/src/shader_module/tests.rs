//! 通用核与Surface政策分开验证；这些CPU测试不代替设备/Host/Python验收。
mod diagnostics;
mod fixtures;
mod graphics_library;
mod layout;
mod library;
mod limits;
mod modules;
mod multi_library;
mod normalized_packing;
mod resources;
mod sampling;
mod specialization;
mod uniformity;
mod workgroup;
use super::*;

fn compile(source: &str) -> std::sync::Arc<CompiledShaderModule> {
    compile_shader_module(source, "module.wgsl", &ShaderModuleOptions::default()).unwrap()
}

mod surface_link_probe;

mod uniformity_scaling;

mod numeric_shapes;

mod ldexp_hlsl;

mod f16_finiteness;

mod f16_overrides;
mod wgsl_literals;
