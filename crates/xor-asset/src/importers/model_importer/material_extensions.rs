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
                | "KHR_materials_emissive_strength"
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
        emissive_strength(material)?;
        specular::validate_definition(material, texture_count)?;
        glass::validate_definition(material, texture_count)?;
        surface_layers::validate_definition(material, texture_count)?;
    }
    Ok(())
}

/// 保留扩展是否存在。先校验 glTF 的原始数字，不能把负极小值舍入成合法零。
pub(super) fn emissive_strength(material: &serde_json::Value) -> XorResult<Option<f32>> {
    let extensions = &material["extensions"];
    let Some(value) = extensions.get("KHR_materials_emissive_strength") else {
        return Ok(None);
    };
    if extensions.get("KHR_materials_unlit").is_some() {
        return Err(XorError::message("自发光强度不能与 Unlit 共用"));
    }
    let fields = value
        .as_object()
        .ok_or_else(|| XorError::message("自发光扩展须为对象"))?;
    if fields
        .keys()
        .any(|k| !matches!(k.as_str(), "emissiveStrength" | "extras" | "extensions"))
        || fields.get("extensions").is_some_and(|v| !v.is_object())
    {
        return Err(XorError::message("自发光扩展字段不符合合同"));
    }
    let raw = match fields.get("emissiveStrength") {
        None => 1.0,
        Some(v) => v
            .as_f64()
            .ok_or_else(|| XorError::message("自发光强度须为数字"))?,
    };
    let factor = raw as f32;
    if !raw.is_finite() || raw < 0.0 || !factor.is_finite() || (raw > 0.0 && factor == 0.0) {
        return Err(XorError::message("自发光强度须非负且可由 f32 表示"));
    }
    Ok(Some(factor))
}
