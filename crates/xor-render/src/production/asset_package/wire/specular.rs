//! V13可控高光的严格值/覆写/两槽协议；所有名称和坐标沿原冷限额收费。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use super::surface::{optional, write_optional};
use xor_asset::{
    MaterialSpecularTextures, SpecularParameterOverrides, SpecularParameters,
    SpecularTextureCoordinates, SpecularTextureSamplers,
};

pub(super) fn read_ior(r: &mut Reader<'_>) -> Result<f32, Error> {
    let value = r.f32()?;
    xor_asset::validate_material_ior(value).map_err(|e| Error::invalid("IOR", "", e))?;
    Ok(value)
}
pub(super) fn write_ior(w: &mut Writer, value: &f32) -> Result<(), Error> {
    xor_asset::validate_material_ior(*value).map_err(|e| Error::invalid("IOR", "", e))?;
    w.f32(*value)
}

pub(super) fn read_parameters(r: &mut Reader<'_>) -> Result<SpecularParameters, Error> {
    let p = SpecularParameters {
        factor: r.f32()?,
        color: super::surface::floats(r)?,
    };
    p.validate().map_err(|e| Error::invalid("高光", "", e))?;
    Ok(p)
}
pub(super) fn write_parameters(w: &mut Writer, p: &SpecularParameters) -> Result<(), Error> {
    p.validate().map_err(|e| Error::invalid("高光", "", e))?;
    w.f32(p.factor)?;
    super::surface::write_floats(w, &p.color)
}
pub(super) fn read_overrides(r: &mut Reader<'_>) -> Result<SpecularParameterOverrides, Error> {
    let p = SpecularParameterOverrides {
        factor: optional(r, |r| r.f32())?,
        color: optional(r, super::surface::floats)?,
    };
    p.validate()
        .map_err(|e| Error::invalid("高光覆写", "", e))?;
    Ok(p)
}
pub(super) fn write_overrides(w: &mut Writer, p: &SpecularParameterOverrides) -> Result<(), Error> {
    p.validate()
        .map_err(|e| Error::invalid("高光覆写", "", e))?;
    write_optional(w, &p.factor, |w, v| w.f32(*v))?;
    write_optional(w, &p.color, |w, v| super::surface::write_floats(w, v))
}
pub(super) fn read_textures(r: &mut Reader<'_>) -> Result<MaterialSpecularTextures, Error> {
    Ok(MaterialSpecularTextures {
        factor: r.optional_string()?,
        color: r.optional_string()?,
        samplers: SpecularTextureSamplers::from_slots(super::samplers::read_slots(r)?),
        coordinates: SpecularTextureCoordinates::from_slots(super::coordinates::read_slots(r)?),
    })
}
pub(super) fn write_textures(w: &mut Writer, t: &MaterialSpecularTextures) -> Result<(), Error> {
    for name in [&t.factor, &t.color] {
        w.optional_string(name)?;
    }
    super::samplers::write_slots(w, t.samplers.slots())?;
    super::coordinates::write_slots(w, t.coordinates.slots())
}
