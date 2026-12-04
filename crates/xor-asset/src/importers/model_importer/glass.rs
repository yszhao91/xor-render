//! 同次捕获JSON/texture表解析玻璃；孤立volume保存为inert，不代替拓扑证明。
use super::*;
mod raw;
pub(super) fn transmission(
    m: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Option<ModelTransmissionData>> {
    let Some(v) = m
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_transmission"))
    else {
        return Ok(None);
    };
    let (r, parameters) = raw::transmission(v)?;
    let factor_texture = r
        .transmission_texture
        .as_ref()
        .map(|v| reference(v, textures))
        .transpose()?;
    let result = ModelTransmissionData {
        parameters,
        factor_texture,
    };
    result.validate()?;
    Ok(Some(result))
}
pub(super) fn volume(
    m: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Option<ModelVolumeData>> {
    let Some(v) = m
        .get("extensions")
        .and_then(|e| e.get("KHR_materials_volume"))
    else {
        return Ok(None);
    };
    let (r, parameters) = raw::volume(v)?;
    let thickness_texture = r
        .thickness_texture
        .as_ref()
        .map(|v| reference(v, textures))
        .transpose()?;
    let result = ModelVolumeData {
        parameters,
        thickness_texture,
    };
    result.validate()?;
    Ok(Some(result))
}
fn reference(
    v: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<ModelTextureReference> {
    let (index, coord) = raw::info(v, textures.len())?;
    material::reference(
        textures[index].clone(),
        coord,
        crate::TextureMipRecipe::LinearData,
        v,
    )
}
pub(super) fn validate_definition(m: &serde_json::Value, count: usize) -> XorResult<()> {
    let Some(e) = m.get("extensions") else {
        return Ok(());
    };
    if let Some(v) = e.get("KHR_materials_transmission") {
        let (r, _) = raw::transmission(v)?;
        if let Some(t) = &r.transmission_texture {
            raw::info(t, count)?;
        }
    }
    if let Some(v) = e.get("KHR_materials_volume") {
        let (r, _) = raw::volume(v)?;
        if let Some(t) = &r.thickness_texture {
            raw::info(t, count)?;
        }
    }
    Ok(())
}
/// 保存本次烘焙的真实变换。旧的显式体积必须有效；普通静态面可缺少可逆度量。
pub(super) fn metric(
    matrix: transform::Matrix,
    required: bool,
) -> XorResult<Option<crate::ModelVolumeTransform>> {
    let result = crate::ModelVolumeTransform {
        baked_from_mesh: std::array::from_fn(|c| std::array::from_fn(|r| matrix[c][r])),
    };
    match result.validate() {
        Ok(()) => Ok(Some(result)),
        Err(error) if required => Err(error),
        Err(_) => Ok(None),
    }
}
