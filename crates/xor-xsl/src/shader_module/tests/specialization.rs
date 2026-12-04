//! 显式特化的CPU语义合同；真实设备Dispatch和资源生命周期另由Host验收。
mod export_layout;
mod identity;
mod layouts;
mod predeclared;
mod rejection;
mod stage;
use super::*;
use std::sync::Arc;

const SCALARS: &str = r#"
@id(7) override gain:f32=0.5;
override count:u32=3u;
override signed_value:i32=-2;
override enabled:bool=true;
@group(0) @binding(0) var<storage,read_write> output_values:array<f32>;
@compute @workgroup_size(1) fn kernel7() {
    output_values[0]=select(0.0,gain,enabled)+f32(count)+f32(signed_value);
}
"#;
fn named(name: &str, value: ShaderModuleScalarValue) -> ShaderModuleOverrideValue {
    ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Name(name.into()),
        value,
    }
}
fn identified(id: u16, value: ShaderModuleScalarValue) -> ShaderModuleOverrideValue {
    ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(id),
        value,
    }
}
fn specialize(
    program: &CompiledShaderModule,
    entry: &str,
    values: &[ShaderModuleOverrideValue],
) -> Arc<CompiledShaderModule> {
    specialize_shader_module(program, entry, values, Default::default()).unwrap()
}
