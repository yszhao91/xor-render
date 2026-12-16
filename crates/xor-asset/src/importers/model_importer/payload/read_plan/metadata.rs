//! 小JSON目录原版本/presence与record边界，完整bank不在此分配。
use super::*;
pub(super) fn validate(
    value: &serde_json::Value,
    version: u16,
    limits: ModelImportLimits,
) -> XorResult<u64> {
    for mesh in value["meshes"].as_array().expect("上面已验证") {
        if mesh
            .get("volume_transform")
            .is_some_and(|v| version < 8 || v.is_null())
        {
            return Err(fail("体积metric需要模型v8且不能显式null"));
        }
    }
    if value
        .get("dynamic_scene")
        .is_some_and(|v| version < 9 || !v.is_object())
    {
        return Err(fail("动态源需要v9且不能null"));
    }
    morph::metadata(value, version)?;
    let mut bounds_records = 0u64;
    for mesh in value["meshes"].as_array().expect("已检查") {
        if mesh
            .get("skin_binding")
            .is_some_and(|v| version < 9 || !v.is_object())
        {
            return Err(fail("skin需要v9且不能null"));
        }
        bounds_records = checked_add(
            bounds_records,
            mesh["skin_binding"]["joint_bounds"]
                .as_array()
                .map_or(0, |v| v.len()) as u64,
        )?;
        if mesh["skin_binding"]["joint_bounds"]
            .as_array()
            .is_some_and(|v| v.len() > limits.max_records as usize)
        {
            return Err(source::budget_error());
        }
    }
    for material in value["materials"].as_array().expect("上面已验证") {
        if let Some(bits) = material.get("emissive_strength") {
            let value = bits
                .as_u64()
                .and_then(|i| u32::try_from(i).ok())
                .map(f32::from_bits);
            if version < 14 || !value.is_some_and(|v| v.is_finite() && v >= 0.0) {
                return Err(fail("自发光强度需要 Model14 的有限非负位值"));
            }
        }
        for key in ["anisotropy", "sheen"] {
            if material
                .get(key)
                .is_some_and(|v| version < 10 || !v.is_object())
            {
                return Err(fail("各向异性/Sheen需要Model10且不能显式null"));
            }
        }
        for key in ["transmission", "volume"] {
            if material
                .get(key)
                .is_some_and(|v| version < 8 || !v.is_object())
            {
                return Err(fail("玻璃需要模型v8且不能显式null"));
            }
        }
        for key in ["ior", "specular"] {
            if let Some(value) = material.get(key) {
                if version < 7 || value.is_null() {
                    return Err(fail("IOR/高光需要模型v7且不能显式null"));
                }
            }
        }
        if let Some(coat) = material.get("clearcoat") {
            if version < 6 || !coat.is_object() {
                return Err(fail("涂层需要模型v6且不能显式null"));
            }
        }
    }
    Ok(bounds_records)
}
