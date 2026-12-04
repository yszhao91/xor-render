//! 资源包逐实际WGSL重载/反射验收；这不是Host/GPU产品完成证明。
mod access;
mod declarations;
mod rejection;
mod sampling;
mod stages;
use super::*;
use crate::shader_module::{
    ShaderModuleResourceKind, ShaderModuleStage, ShaderModuleTarget, ShaderTextureClass,
    ShaderTextureDimension,
};
fn compile_with(
    source: &str,
    capabilities: naga::valid::Capabilities,
) -> Arc<CompiledShaderModule> {
    let target = ShaderModuleTarget::from_naga29_bits(capabilities.bits()).unwrap();
    compile_python_module(
        source,
        "纹理资源.xsl",
        &ShaderModuleOptions {
            target,
            ..Default::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}\n{source}"))
}
fn fragment(declarations: &str, expression: &str) -> Arc<CompiledShaderModule> {
    compile(&format!(
        "{declarations}\n@fragment()\ndef main(uv:location[vec2,0])->location[vec4,0]:\n    return {expression}\n"
    ))
}
const TEX2D: &str =
    "image:texture_2d[f32]=resource(group=0,binding=0)\nlinear:sampler=resource(group=0,binding=1)";
