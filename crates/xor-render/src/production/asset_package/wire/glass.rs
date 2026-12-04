//! V14透射、体积及原节点尺度的唯一冷协议；无限距离用标签保真。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use super::surface::{floats, optional, write_floats, write_optional};
use xor_asset::{
    MaterialTransmissionTextures, MaterialVolumeTextures, ModelVolumeTransform,
    TransmissionParameterOverrides, TransmissionParameters, TransmissionTextureCoordinates,
    TransmissionTextureSamplers, VolumeAttenuationDistance, VolumeParameterOverrides,
    VolumeParameters, VolumeTextureCoordinates, VolumeTextureSamplers,
};

pub(super) fn read_transmission(r: &mut Reader<'_>) -> Result<TransmissionParameters, Error> {
    let value = TransmissionParameters { factor: r.f32()? };
    value
        .validate()
        .map_err(|e| Error::invalid("透射", "", e))?;
    Ok(value)
}
pub(super) fn write_transmission(
    w: &mut Writer,
    value: &TransmissionParameters,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("透射", "", e))?;
    w.f32(value.factor)
}
pub(super) fn read_transmission_overrides(
    r: &mut Reader<'_>,
) -> Result<TransmissionParameterOverrides, Error> {
    let value = TransmissionParameterOverrides {
        factor: optional(r, |r| r.f32())?,
    };
    value
        .validate()
        .map_err(|e| Error::invalid("透射覆写", "", e))?;
    Ok(value)
}
pub(super) fn write_transmission_overrides(
    w: &mut Writer,
    value: &TransmissionParameterOverrides,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("透射覆写", "", e))?;
    write_optional(w, &value.factor, |w, v| w.f32(*v))
}

fn read_distance(r: &mut Reader<'_>) -> Result<VolumeAttenuationDistance, Error> {
    let value = match r.u8()? {
        0 => VolumeAttenuationDistance::Infinite,
        1 => VolumeAttenuationDistance::Finite(r.f32()?),
        _ => return Err(Error::invalid("吸收距离", "", "未知有限/无限标签")),
    };
    value
        .validate()
        .map_err(|e| Error::invalid("吸收距离", "", e))?;
    Ok(value)
}
fn write_distance(w: &mut Writer, value: &VolumeAttenuationDistance) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("吸收距离", "", e))?;
    match *value {
        VolumeAttenuationDistance::Infinite => w.u8(0),
        VolumeAttenuationDistance::Finite(distance) => {
            w.u8(1)?;
            w.f32(distance)
        }
    }
}
pub(super) fn read_volume(r: &mut Reader<'_>) -> Result<VolumeParameters, Error> {
    let value = VolumeParameters {
        thickness: r.f32()?,
        attenuation_distance: read_distance(r)?,
        attenuation_color: floats(r)?,
    };
    value
        .validate()
        .map_err(|e| Error::invalid("体积", "", e))?;
    Ok(value)
}
pub(super) fn write_volume(w: &mut Writer, value: &VolumeParameters) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("体积", "", e))?;
    w.f32(value.thickness)?;
    write_distance(w, &value.attenuation_distance)?;
    write_floats(w, &value.attenuation_color)
}
pub(super) fn read_volume_overrides(r: &mut Reader<'_>) -> Result<VolumeParameterOverrides, Error> {
    let value = VolumeParameterOverrides {
        thickness: optional(r, |r| r.f32())?,
        attenuation_distance: optional(r, read_distance)?,
        attenuation_color: optional(r, floats)?,
    };
    value
        .validate()
        .map_err(|e| Error::invalid("体积覆写", "", e))?;
    Ok(value)
}
pub(super) fn write_volume_overrides(
    w: &mut Writer,
    value: &VolumeParameterOverrides,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("体积覆写", "", e))?;
    write_optional(w, &value.thickness, |w, v| w.f32(*v))?;
    write_optional(w, &value.attenuation_distance, write_distance)?;
    write_optional(w, &value.attenuation_color, |w, v| write_floats(w, v))
}

pub(super) fn read_transmission_textures(
    r: &mut Reader<'_>,
) -> Result<MaterialTransmissionTextures, Error> {
    let value = MaterialTransmissionTextures {
        factor: r.optional_string()?,
        samplers: TransmissionTextureSamplers::from_slots(super::samplers::read_slots(r)?),
        coordinates: TransmissionTextureCoordinates::from_slots(super::coordinates::read_slots(r)?),
    };
    value
        .validate()
        .map_err(|e| Error::invalid("透射纹理", "", e))?;
    Ok(value)
}
pub(super) fn write_transmission_textures(
    w: &mut Writer,
    value: &MaterialTransmissionTextures,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("透射纹理", "", e))?;
    w.optional_string(&value.factor)?;
    super::samplers::write_slots(w, value.samplers.slots())?;
    super::coordinates::write_slots(w, value.coordinates.slots())
}
pub(super) fn read_volume_textures(r: &mut Reader<'_>) -> Result<MaterialVolumeTextures, Error> {
    let value = MaterialVolumeTextures {
        thickness: r.optional_string()?,
        samplers: VolumeTextureSamplers::from_slots(super::samplers::read_slots(r)?),
        coordinates: VolumeTextureCoordinates::from_slots(super::coordinates::read_slots(r)?),
    };
    value
        .validate()
        .map_err(|e| Error::invalid("厚度纹理", "", e))?;
    Ok(value)
}
pub(super) fn write_volume_textures(
    w: &mut Writer,
    value: &MaterialVolumeTextures,
) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("厚度纹理", "", e))?;
    w.optional_string(&value.thickness)?;
    super::samplers::write_slots(w, value.samplers.slots())?;
    super::coordinates::write_slots(w, value.coordinates.slots())
}

pub(super) fn read_metric(r: &mut Reader<'_>) -> Result<ModelVolumeTransform, Error> {
    let mut baked_from_mesh = [[0.0; 3]; 3];
    for column in &mut baked_from_mesh {
        for value in column {
            *value = f64::from_bits(r.u64()?);
        }
    }
    let metric = ModelVolumeTransform { baked_from_mesh };
    metric
        .validate()
        .map_err(|e| Error::invalid("体积原节点变换", "", e))?;
    Ok(metric)
}
pub(super) fn write_metric(w: &mut Writer, value: &ModelVolumeTransform) -> Result<(), Error> {
    value
        .validate()
        .map_err(|e| Error::invalid("体积原节点变换", "", e))?;
    for column in value.baked_from_mesh {
        for component in column {
            w.u64(component.to_bits())?;
        }
    }
    Ok(())
}
