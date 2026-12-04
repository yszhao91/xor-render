use super::{optional, write_optional};
use crate::production::RenderMaterialTextures;
use crate::production::asset_package::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
pub(in crate::production::asset_package) fn textures(
    r: &mut Reader<'_>,
) -> Result<RenderMaterialTextures, Error> {
    Ok(RenderMaterialTextures {
        anisotropy: { optional(r, super::super::anisotropy::read_textures)? },
        sheen: { optional(r, super::super::sheen::read_textures)? },
        base_color: r.optional_string()?,
        normal: r.optional_string()?,
        metallic_roughness: r.optional_string()?,
        occlusion: r.optional_string()?,
        emissive: r.optional_string()?,
        samplers: { super::super::samplers::read(r)? },
        coordinates: { super::super::coordinates::read(r)? },
        transmission: { optional(r, super::super::glass::read_transmission_textures)? },
        volume: { optional(r, super::super::glass::read_volume_textures)? },
        specular: { optional(r, super::super::specular::read_textures)? },
        clearcoat: { optional(r, super::super::clearcoat::read_textures)? },
    })
}
pub(in crate::production::asset_package) fn write_textures(
    w: &mut Writer,
    t: &RenderMaterialTextures,
) -> Result<(), Error> {
    write_optional(w, &t.anisotropy, super::super::anisotropy::write_textures)?;
    write_optional(w, &t.sheen, super::super::sheen::write_textures)?;

    for slot in [
        &t.base_color,
        &t.normal,
        &t.metallic_roughness,
        &t.occlusion,
        &t.emissive,
    ] {
        w.optional_string(slot)?;
    }

    super::super::samplers::write(w, t.samplers)?;

    super::super::coordinates::write(w, t.coordinates)?;

    write_optional(
        w,
        &t.transmission,
        super::super::glass::write_transmission_textures,
    )?;
    write_optional(w, &t.volume, super::super::glass::write_volume_textures)?;

    write_optional(w, &t.specular, super::super::specular::write_textures)?;

    write_optional(w, &t.clearcoat, super::super::clearcoat::write_textures)?;

    Ok(())
}
