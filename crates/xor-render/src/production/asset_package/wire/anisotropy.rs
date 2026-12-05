//! V16各向异性显式声明/逐字段覆盖与线性RG/B采样唯一协议。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use super::surface::{optional, write_optional};
use xor_asset::{
    AnisotropyParameterOverrides, AnisotropyParameters, AnisotropyTextureCoordinates,
    AnisotropyTextureSamplers, MaterialAnisotropyTextures,
};

pub(super) fn read_parameters(r: &mut Reader<'_>) -> Result<AnisotropyParameters, Error> {
    let value = AnisotropyParameters {
        strength: r.f32()?,
        rotation: r.f32()?,
    };
    value
        .validate()
        .map_err(|e| Error::invalid("各向异性", "", e))?;
    Ok(value)
}
pub(super) fn write_parameters(w: &mut Writer, value: &AnisotropyParameters) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("各向异性", "", e))?;
    w.f32(value.strength)?;
    w.f32(value.rotation)
}
pub(super) fn read_overrides(r: &mut Reader<'_>) -> Result<AnisotropyParameterOverrides, Error> {
    let value = AnisotropyParameterOverrides {
        strength: optional(r, |r| r.f32())?,
        rotation: optional(r, |r| r.f32())?,
    };
    value
        .validate()
        .map_err(|e| Error::invalid("各向异性覆盖", "", e))?;
    Ok(value)
}
pub(super) fn write_overrides(
    w: &mut Writer,
    value: &AnisotropyParameterOverrides,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("各向异性覆盖", "", e))?;
    write_optional(w, &value.strength, |w, v| w.f32(*v))?;
    write_optional(w, &value.rotation, |w, v| w.f32(*v))
}
pub(super) fn read_textures(r: &mut Reader<'_>) -> Result<MaterialAnisotropyTextures, Error> {
    let value = MaterialAnisotropyTextures {
        texture: r.optional_string()?,
        samplers: AnisotropyTextureSamplers::from_slots(super::samplers::read_slots(r)?),
        coordinates: AnisotropyTextureCoordinates::from_slots(super::coordinates::read_slots(r)?),
    };
    value
        .validate()
        .map_err(|e| Error::invalid("各向异性纹理", "", e))?;
    Ok(value)
}
pub(super) fn write_textures(
    w: &mut Writer,
    value: &MaterialAnisotropyTextures,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("各向异性纹理", "", e))?;
    w.optional_string(&value.texture)?;
    super::samplers::write_slots(w, value.samplers.slots())?;
    super::coordinates::write_slots(w, value.coordinates.slots())
}
