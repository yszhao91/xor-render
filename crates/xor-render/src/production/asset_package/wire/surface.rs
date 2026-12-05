use crate::production::RenderMaterialSurface;
use crate::production::asset_package::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
mod common;
mod textures;
pub(in crate::production::asset_package) use common::{
    alpha, coverage, floats, optional, write_alpha, write_coverage, write_floats, write_optional,
};
pub(in crate::production::asset_package) use textures::{textures, write_textures};
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
) -> Result<RenderMaterialSurface, Error> {
    Ok(RenderMaterialSurface {
        anisotropy: { optional(r, super::anisotropy::read_parameters)? },
        sheen: { optional(r, super::sheen::read_parameters)? },
        base_color: floats(r)?,
        metallic: r.f32()?,
        roughness: r.f32()?,
        emissive_color: floats(r)?,
        emissive_strength: r.f32()?,
        normal_scale: r.f32()?,
        occlusion_strength: r.f32()?,
        unlit: r.boolean()?,
        double_sided: r.boolean()?,
        alpha_mode: alpha(r)?,
        alpha_cutoff: r.f32()?,
        mask_coverage: { coverage(r)? },
        transmission: { optional(r, super::glass::read_transmission)? },
        volume: { optional(r, super::glass::read_volume)? },
        specular: { optional(r, super::specular::read_parameters)? },
        ior: { optional(r, super::specular::read_ior)? },
        clearcoat: { optional(r, super::clearcoat::read_parameters)? },
    })
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    s: &RenderMaterialSurface,
) -> Result<(), Error> {
    write_optional(w, &s.anisotropy, super::anisotropy::write_parameters)?;
    write_optional(w, &s.sheen, super::sheen::write_parameters)?;

    write_floats(w, &s.base_color)?;
    w.f32(s.metallic)?;
    w.f32(s.roughness)?;
    write_floats(w, &s.emissive_color)?;
    w.f32(s.emissive_strength)?;
    w.f32(s.normal_scale)?;
    w.f32(s.occlusion_strength)?;
    w.boolean(s.unlit)?;
    w.boolean(s.double_sided)?;
    write_alpha(w, s.alpha_mode)?;
    w.f32(s.alpha_cutoff)?;

    write_coverage(w, s.mask_coverage)?;

    write_optional(w, &s.transmission, super::glass::write_transmission)?;
    write_optional(w, &s.volume, super::glass::write_volume)?;

    write_optional(w, &s.specular, super::specular::write_parameters)?;
    write_optional(w, &s.ior, super::specular::write_ior)?;

    write_optional(w, &s.clearcoat, super::clearcoat::write_parameters)?;

    Ok(())
}
