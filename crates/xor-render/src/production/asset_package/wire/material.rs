use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use super::surface::{self, optional, write_optional};
use crate::production::{
    RenderMaterialAsset, RenderMaterialInstanceAsset, RenderMaterialOverrides,
};

pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
) -> Result<RenderMaterialAsset, Error> {
    Ok(RenderMaterialAsset {
        key: r.string()?,
        revision: r.u64()?,
        label: r.string()?,
        surface: surface::read(r)?,
        textures: surface::textures(r)?,
        program: super::material_program::read(r)?,
        named_parameters: r.named_overrides()?,
    })
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    m: &RenderMaterialAsset,
) -> Result<(), Error> {
    w.string(&m.key)?;
    w.u64(m.revision)?;
    w.string(&m.label)?;
    surface::write(w, &m.surface)?;
    surface::write_textures(w, &m.textures)?;
    super::material_program::write(w, &m.program)?;
    w.named_overrides(&m.named_parameters)
}
pub(in crate::production::asset_package) fn read_instance(
    r: &mut Reader<'_>,
) -> Result<RenderMaterialInstanceAsset, Error> {
    let key = r.string()?;
    let revision = r.u64()?;
    let label = r.string()?;
    let parent = r.string()?;
    Ok(RenderMaterialInstanceAsset {
        key,
        revision,
        label,
        parent,
        overrides: RenderMaterialOverrides {
            anisotropy: { optional(r, super::anisotropy::read_overrides)? },
            sheen: { optional(r, super::sheen::read_overrides)? },
            base_color: optional(r, surface::floats)?,
            metallic: optional(r, |r| r.f32())?,
            roughness: optional(r, |r| r.f32())?,
            emissive_color: optional(r, surface::floats)?,
            emissive_strength: optional(r, |r| r.f32())?,
            normal_scale: optional(r, |r| r.f32())?,
            occlusion_strength: optional(r, |r| r.f32())?,
            unlit: optional(r, |r| r.boolean())?,
            double_sided: optional(r, |r| r.boolean())?,
            alpha_mode: optional(r, surface::alpha)?,
            alpha_cutoff: optional(r, |r| r.f32())?,
            mask_coverage: { optional(r, surface::coverage)? },
            transmission: { optional(r, super::glass::read_transmission_overrides)? },
            volume: { optional(r, super::glass::read_volume_overrides)? },
            specular: { optional(r, super::specular::read_overrides)? },
            ior: { optional(r, super::specular::read_ior)? },
            clearcoat: { optional(r, super::clearcoat::read_overrides)? },
            textures: surface::textures(r)?,
            program: super::material_program::read_override(r)?,
            named_parameters: r.named_overrides()?,
        },
    })
}
pub(in crate::production::asset_package) fn write_instance(
    w: &mut Writer,
    m: &RenderMaterialInstanceAsset,
) -> Result<(), Error> {
    w.string(&m.key)?;
    w.u64(m.revision)?;
    w.string(&m.label)?;
    w.string(&m.parent)?;
    let o = &m.overrides;

    write_optional(w, &o.anisotropy, super::anisotropy::write_overrides)?;
    write_optional(w, &o.sheen, super::sheen::write_overrides)?;

    write_optional(w, &o.base_color, |w, v| surface::write_floats(w, v))?;
    write_optional(w, &o.metallic, |w, v| w.f32(*v))?;
    write_optional(w, &o.roughness, |w, v| w.f32(*v))?;
    write_optional(w, &o.emissive_color, |w, v| surface::write_floats(w, v))?;
    write_optional(w, &o.emissive_strength, |w, v| w.f32(*v))?;
    write_optional(w, &o.normal_scale, |w, v| w.f32(*v))?;
    write_optional(w, &o.occlusion_strength, |w, v| w.f32(*v))?;
    write_optional(w, &o.unlit, |w, v| w.boolean(*v))?;
    write_optional(w, &o.double_sided, |w, v| w.boolean(*v))?;
    write_optional(w, &o.alpha_mode, |w, v| surface::write_alpha(w, *v))?;
    write_optional(w, &o.alpha_cutoff, |w, v| w.f32(*v))?;

    write_optional(w, &o.mask_coverage, |w, v| surface::write_coverage(w, *v))?;

    write_optional(
        w,
        &o.transmission,
        super::glass::write_transmission_overrides,
    )?;
    write_optional(w, &o.volume, super::glass::write_volume_overrides)?;

    write_optional(w, &o.specular, super::specular::write_overrides)?;
    write_optional(w, &o.ior, super::specular::write_ior)?;

    write_optional(w, &o.clearcoat, super::clearcoat::write_overrides)?;

    surface::write_textures(w, &o.textures)?;
    super::material_program::write_override(w, &o.program)?;
    w.named_overrides(&o.named_parameters)
}
