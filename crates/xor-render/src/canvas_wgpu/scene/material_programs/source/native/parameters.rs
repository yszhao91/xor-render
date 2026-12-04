//! 参数wrapper只借受验证外名/type/slot与Core可信host身份，银行数学不变。
use super::super::super::directory::error;
use crate::canvas_wgpu::CanvasRenderError;
use xor_xsl::{
    native_wgsl::{NativeWgslProgram, SurfaceHostInterface},
    MaterialParameterType as Type,
};

pub(super) fn wrappers(
    module: &NativeWgslProgram,
    host: &SurfaceHostInterface,
) -> Result<String, CanvasRenderError> {
    let interface = module.parameter_interface();
    let mut mask = 0u32;
    let mut result = String::new();
    for import in &host.bindings.parameters {
        let declaration = interface
            .get(&import.parameter_name)
            .ok_or_else(|| error("参数导入外名不存在于同版接口"))?;
        if declaration.value_type() != import.value_type
            || interface.slot(&import.parameter_name) != Some(import.slot as usize)
            || import.slot >= 32
            || mask & (1 << import.slot) != 0
        {
            return Err(error("参数导入可达性、类型、规范槽或唯一身份不一致"));
        }
        mask |= 1 << import.slot;
        let value = match import.value_type {
            Type::Bool => "cell.x!=0u",
            Type::U32 => "cell.x",
            Type::I32 => "bitcast<i32>(cell.x)",
            Type::F32 => "bitcast<f32>(cell.x)",
            Type::Vec2 => "bitcast<vec2<f32>>(cell.xy)",
            Type::Vec3 => "bitcast<vec3<f32>>(cell.xyz)",
            Type::Vec4 => "bitcast<vec4<f32>>(cell)",
        };
        let wrapper = format!(
            "fn {}(parameters:{})->{}{{let cell=xsl_named_cell(parameters.{},{}u);return {value};}}\n",
            import.name,
            host.exports.parameters,
            import.value_type.wgsl_type_name(),
            host.exports.parameter_descriptor_field,
            import.slot
        );
        result.push_str(&wrapper);
    }
    if mask != module.reflection().named_parameter_mask {
        return Err(error("参数可达反射与发射导入不一致"));
    }
    Ok(result)
}
