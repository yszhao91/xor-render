//! Params/Surface声明由公共目录生成，原Input/TextureLoad片段保留唯一WGSL原件。
mod layout;
pub(super) use layout::validate_layout;

/// 当前完整函数值ABI；仅在冷编译生成，不新增缓存、build脚本或第二布局权威。
pub fn abi_source() -> String {
    let mut source = include_str!("abi.wgsl").to_owned();
    source.push_str("\nstruct XorMaterialParameters {\n");
    for index in 0..11 {
        if index == 7 {
            source.push_str("named_parameters:vec4<u32>,\n");
            continue;
        }
        let field = crate::material_fields()
            .iter()
            .find(|field| field.parameter.is_some_and(|p| p.index == index))
            .expect("固定raw ABI目录完整");
        source.push_str(&format!(
            "{}:{},\n",
            field.name,
            field.parameter.unwrap().value_type.wgsl_type_name()
        ));
    }
    source.push_str("}\nstruct XorSurface {\n");
    for field in crate::MaterialSurfaceField::ALL {
        let field = field.descriptor();
        source.push_str(&format!(
            "{}:{},\n",
            field.name,
            field.surface.unwrap().location.value_type.wgsl_type_name()
        ));
    }
    source.push_str("connected:u32,\n}\n");
    source
}
