//! required豁免与实际材质能力分离；不绕过glTF核心验证，不静默忽略互斥扩展。
use super::*;
pub(super) mod texture_info;

pub(super) fn validate_selected(raw: &serde_json::Value) -> XorResult<()> {
    let Some(value) = raw.get("extensions") else {
        return Ok(());
    };
    let extensions = value
        .as_object()
        .ok_or_else(|| XorError::message("材质extensions须为对象"))?;
    if extensions.keys().any(|name| {
        !matches!(
            name.as_str(),
            "KHR_materials_clearcoat"
                | "KHR_materials_ior"
                | "KHR_materials_specular"
                | "KHR_materials_transmission"
                | "KHR_materials_volume"
                | "KHR_materials_anisotropy"
                | "KHR_materials_sheen"
        )
    }) {
        return Err(XorError::message("Static材质含未支持或互斥扩展"));
    }
    Ok(())
}

pub(super) fn validate_definitions(
    json: &serde_json::Value,
    texture_count: usize,
) -> XorResult<()> {
    clearcoat::validate_definitions(json, texture_count)?;
    for material in json["materials"].as_array().into_iter().flatten() {
        let Some(value) = material.get("extensions") else {
            continue;
        };
        let extensions = value
            .as_object()
            .ok_or_else(|| XorError::message("材质extensions须为对象"))?;
        let new = extensions.contains_key("KHR_materials_ior")
            || extensions.contains_key("KHR_materials_specular")
            || extensions.contains_key("KHR_materials_transmission")
            || extensions.contains_key("KHR_materials_volume")
            || extensions.contains_key("KHR_materials_anisotropy")
            || extensions.contains_key("KHR_materials_sheen");
        if new
            && (extensions.contains_key("KHR_materials_unlit")
                || extensions.contains_key("KHR_materials_pbrSpecularGlossiness"))
        {
            return Err(XorError::message(
                "IOR/高光与Unlit/SpecularGlossiness规范互斥",
            ));
        }
        specular::validate_definition(material, texture_count)?;
        glass::validate_definition(material, texture_count)?;
        surface_layers::validate_definition(material, texture_count)?;
    }
    Ok(())
}
