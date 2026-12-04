//! 签名取自同一已验证ABI IR与字段Owner；与portable writer资格无关。
use super::*;
use crate::native_wgsl::*;
/// 生成一次规范Host目录，Renderer只复用名字/字段与现wrapper数学。
pub fn host_interface(program: &NativeWgslProgram) -> Result<SurfaceHostInterface> {
    let module = &program._module;
    super::super::abi::validate_layout(module).map_err(|e| fail(Kind::Reflection, e))?;
    let mut exports = NativeWgslExports {
        material: "material".into(),
        input: "XorSurfaceInput".into(),
        parameters: "XorMaterialParameters".into(),
        surface: "XorSurface".into(),
        surface_fields: Default::default(),
        surface_connected: String::new(),
        input_uv_fields: Default::default(),
        parameter_descriptor_field: String::new(),
        texture_load_result: "XorTextureLoad".into(),
        texture_load_fields: Default::default(),
    };
    let field_error = |e: String| fail(Kind::Reflection, e);
    exports.input_uv_fields =
        super::super::emission::layout::input_uv_fields(module, &exports).map_err(field_error)?;
    (exports.surface_fields, exports.surface_connected) =
        super::super::emission::layout::surface_fields(module, &exports).map_err(field_error)?;
    exports.parameter_descriptor_field =
        super::super::parameter_imports::descriptor_field(module, &exports).map_err(field_error)?;
    exports.texture_load_fields =
        super::super::emission::layout::texture_load_fields(module, &exports)
            .map_err(field_error)?;
    let textures = super::super::intrinsics::identify(module, program.material)
        .into_iter()
        .filter(|import| import.used_by_material)
        .map(|import| SurfaceHostTextureBinding {
            slot: import.slot,
            operation: import.operation,
            name: format!(
                "{}_host_function",
                super::super::intrinsics::symbol(import.slot, import.operation)
            ),
        })
        .collect();
    let parameters = super::super::parameter_imports::identify(
        module,
        program.material,
        program.parameter_interface(),
    )
    .into_iter()
    .filter(|import| import.used_by_material)
    .map(|import| {
        let declaration = &program.parameter_interface().declarations()[import.slot as usize];
        SurfaceHostParameterBinding {
            parameter_name: declaration.name().into(),
            slot: import.slot,
            value_type: declaration.value_type(),
            name: format!("{}_host_function", declaration.native_symbol()),
        }
    })
    .collect();
    let material_bridge = "xsl_host_material_bridge".to_owned();
    exports.material = material_bridge.clone();
    let bridge_source = format!(
        "fn {material_bridge}(input:{},parameters:{})->{}{{return {}();}}\n",
        exports.input, exports.parameters, exports.surface, exports.surface
    );
    Ok(SurfaceHostInterface {
        exports,
        bridge_source,
        bindings: SurfaceHostBindings {
            material_bridge,
            textures,
            parameters,
        },
    })
}
