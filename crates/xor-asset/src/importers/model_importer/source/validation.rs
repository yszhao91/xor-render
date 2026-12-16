//! 同源完整核心验证，仅精确豁免已实际解析的涂层/IOR/高光required声明。
use super::*;
use gltf::json::{
    validation::{Error, Validate},
    Path as JsonPath,
};

pub(super) fn parse(bytes: &[u8]) -> XorResult<gltf::Gltf> {
    let gltf = gltf::Gltf::from_slice_without_validation(bytes).map_err(io_error)?;
    let root = gltf.document.as_json();
    let supported: Vec<_> = root
        .extensions_required
        .iter()
        .enumerate()
        .filter(|(_, name)| {
            matches!(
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
        })
        .map(|(i, name)| {
            JsonPath::new()
                .field("extensionsRequired")
                .index(i)
                .value_str(name)
        })
        .collect();
    let mut errors = Vec::new();
    root.validate(root, JsonPath::new, &mut |path, error| {
        let path = path();
        if error != Error::Unsupported || !supported.contains(&path) {
            errors.push((path, error));
        }
    });
    if !errors.is_empty() {
        return Err(io_error(gltf::Error::Validation(errors)));
    }
    Ok(gltf)
}
