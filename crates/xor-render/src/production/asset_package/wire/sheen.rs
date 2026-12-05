//! V16 Sheen作者因子、RGB颜色与A粗糙度的独立用途，不复用金属粗糙槽。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use super::surface::{floats, optional, write_floats, write_optional};
use xor_asset::{
    MaterialSheenTextures, SheenParameterOverrides, SheenParameters, SheenTextureCoordinates,
    SheenTextureSamplers,
};

pub(super) fn read_parameters(r: &mut Reader<'_>) -> Result<SheenParameters, Error> {
    let value = SheenParameters {
        color: floats(r)?,
        roughness: r.f32()?,
    };
    value
        .validate()
        .map_err(|e| Error::invalid("Sheen", "", e))?;
    Ok(value)
}
pub(super) fn write_parameters(w: &mut Writer, value: &SheenParameters) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("Sheen", "", e))?;
    write_floats(w, &value.color)?;
    w.f32(value.roughness)
}
pub(super) fn read_overrides(r: &mut Reader<'_>) -> Result<SheenParameterOverrides, Error> {
    let value = SheenParameterOverrides {
        color: optional(r, floats)?,
        roughness: optional(r, |r| r.f32())?,
    };
    value
        .validate()
        .map_err(|e| Error::invalid("Sheen覆盖", "", e))?;
    Ok(value)
}
pub(super) fn write_overrides(
    w: &mut Writer,
    value: &SheenParameterOverrides,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("Sheen覆盖", "", e))?;
    write_optional(w, &value.color, |w, v| write_floats(w, v))?;
    write_optional(w, &value.roughness, |w, v| w.f32(*v))
}
pub(super) fn read_textures(r: &mut Reader<'_>) -> Result<MaterialSheenTextures, Error> {
    let value = MaterialSheenTextures {
        color: r.optional_string()?,
        roughness: r.optional_string()?,
        samplers: SheenTextureSamplers::from_slots(super::samplers::read_slots(r)?),
        coordinates: SheenTextureCoordinates::from_slots(super::coordinates::read_slots(r)?),
    };
    value
        .validate()
        .map_err(|e| Error::invalid("Sheen纹理", "", e))?;
    Ok(value)
}
pub(super) fn write_textures(w: &mut Writer, value: &MaterialSheenTextures) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("Sheen纹理", "", e))?;
    w.optional_string(&value.color)?;
    w.optional_string(&value.roughness)?;
    super::samplers::write_slots(w, value.samplers.slots())?;
    super::coordinates::write_slots(w, value.coordinates.slots())
}
