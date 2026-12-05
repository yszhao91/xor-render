//! V12三参数/三槽独立目录；位码、None继承与Some(default)重置都保持。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use super::surface::{optional, write_optional};
use xor_asset::{
    ClearcoatParameterOverrides, ClearcoatParameters, ClearcoatTextureCoordinates,
    ClearcoatTextureSamplers, MaterialClearcoatTextures,
};

pub(super) fn read_parameters(r: &mut Reader<'_>) -> Result<ClearcoatParameters, Error> {
    let p = ClearcoatParameters {
        factor: r.f32()?,
        roughness: r.f32()?,
        normal_scale: r.f32()?,
    };
    p.validate().map_err(|e| Error::invalid("涂层", "", e))?;
    Ok(p)
}
pub(super) fn write_parameters(w: &mut Writer, p: &ClearcoatParameters) -> Result<(), Error> {
    p.validate().map_err(|e| Error::invalid("涂层", "", e))?;
    for value in [p.factor, p.roughness, p.normal_scale] {
        w.f32(value)?;
    }
    Ok(())
}
pub(super) fn read_overrides(r: &mut Reader<'_>) -> Result<ClearcoatParameterOverrides, Error> {
    let p = ClearcoatParameterOverrides {
        factor: optional(r, |r| r.f32())?,
        roughness: optional(r, |r| r.f32())?,
        normal_scale: optional(r, |r| r.f32())?,
    };
    p.validate()
        .map_err(|e| Error::invalid("涂层覆写", "", e))?;
    Ok(p)
}
pub(super) fn write_overrides(
    w: &mut Writer,
    p: &ClearcoatParameterOverrides,
) -> Result<(), Error> {
    p.validate()
        .map_err(|e| Error::invalid("涂层覆写", "", e))?;
    for value in [&p.factor, &p.roughness, &p.normal_scale] {
        write_optional(w, value, |w, v| w.f32(*v))?;
    }
    Ok(())
}
pub(super) fn read_textures(r: &mut Reader<'_>) -> Result<MaterialClearcoatTextures, Error> {
    Ok(MaterialClearcoatTextures {
        factor: r.optional_string()?,
        roughness: r.optional_string()?,
        normal: r.optional_string()?,
        samplers: ClearcoatTextureSamplers::from_slots(super::samplers::read_slots(r)?),
        coordinates: ClearcoatTextureCoordinates::from_slots(super::coordinates::read_slots(r)?),
    })
}
pub(super) fn write_textures(w: &mut Writer, t: &MaterialClearcoatTextures) -> Result<(), Error> {
    for name in [&t.factor, &t.roughness, &t.normal] {
        w.optional_string(name)?;
    }
    super::samplers::write_slots(w, t.samplers.slots())?;
    super::coordinates::write_slots(w, t.coordinates.slots())
}
