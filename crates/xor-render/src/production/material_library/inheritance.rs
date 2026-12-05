//! 实例覆盖只写明确Some；涂层None继承、Some默认描述显式重置。
use crate::production::{RenderMaterialOverrides, ResolvedRenderMaterial};

pub(super) fn apply_overrides(
    material: &mut ResolvedRenderMaterial,
    overrides: &RenderMaterialOverrides,
) -> Result<(), String> {
    overrides.apply_surface_layers(material)?;
    if let Some(program) = &overrides.program {
        material.program = match program {
            crate::production::material::MaterialProgramOverride::Disabled => None,
            crate::production::material::MaterialProgramOverride::Program(program) => {
                Some(program.clone())
            }
        };
    }
    material.named_parameters = super::super::material::named::resolve(
        material.program.as_deref(),
        Some(&material.named_parameters),
        &overrides.named_parameters,
    )?;
    let surface = &mut material.surface;
    surface.base_color = overrides.base_color.unwrap_or(surface.base_color);
    surface.metallic = overrides.metallic.unwrap_or(surface.metallic);
    surface.roughness = overrides.roughness.unwrap_or(surface.roughness);
    surface.emissive_color = overrides.emissive_color.unwrap_or(surface.emissive_color);
    surface.emissive_strength = overrides
        .emissive_strength
        .unwrap_or(surface.emissive_strength);
    surface.normal_scale = overrides.normal_scale.unwrap_or(surface.normal_scale);
    surface.occlusion_strength = overrides
        .occlusion_strength
        .unwrap_or(surface.occlusion_strength);
    surface.unlit = overrides.unlit.unwrap_or(surface.unlit);
    surface.double_sided = overrides.double_sided.unwrap_or(surface.double_sided);
    surface.alpha_mode = overrides.alpha_mode.unwrap_or(surface.alpha_mode);
    surface.alpha_cutoff = overrides.alpha_cutoff.unwrap_or(surface.alpha_cutoff);
    surface.mask_coverage = overrides.mask_coverage.unwrap_or(surface.mask_coverage);
    if let Some(coat) = &overrides.clearcoat {
        let mut future = surface.clearcoat.unwrap_or_default();
        coat.apply_to(&mut future)
            .map_err(|error| error.to_string())?;
        surface.clearcoat = Some(future);
    }
    if let Some(specular) = &overrides.specular {
        let mut future = surface.specular.unwrap_or_default();
        specular
            .apply_to(&mut future)
            .map_err(|error| error.to_string())?;
        surface.specular = Some(future);
    }
    if let Some(ior) = overrides.ior {
        xor_asset::validate_material_ior(ior).map_err(|error| error.to_string())?;
        surface.ior = Some(ior);
    }
    if let Some(t) = &overrides.transmission {
        let mut future = surface.transmission.unwrap_or_default();
        t.apply_to(&mut future).map_err(|e| e.to_string())?;
        surface.transmission = Some(future);
    }
    if let Some(v) = &overrides.volume {
        let mut future = surface.volume.unwrap_or_default();
        v.apply_to(&mut future).map_err(|e| e.to_string())?;
        surface.volume = Some(future);
    }
    let textures = &overrides.textures;
    override_texture(&mut material.textures.base_color, &textures.base_color);
    override_texture(&mut material.textures.normal, &textures.normal);
    override_texture(
        &mut material.textures.metallic_roughness,
        &textures.metallic_roughness,
    );
    override_texture(&mut material.textures.occlusion, &textures.occlusion);
    override_texture(&mut material.textures.emissive, &textures.emissive);
    material
        .textures
        .samplers
        .apply_overrides(textures.samplers);
    material
        .textures
        .coordinates
        .apply_overrides(textures.coordinates);
    if let Some(source) = &textures.clearcoat {
        let target = material
            .textures
            .clearcoat
            .get_or_insert_with(Default::default);
        override_texture(&mut target.factor, &source.factor);
        override_texture(&mut target.roughness, &source.roughness);
        override_texture(&mut target.normal, &source.normal);
        target.samplers.apply_overrides(&source.samplers);
        target.coordinates.apply_overrides(&source.coordinates);
    }
    if let Some(source) = &textures.specular {
        let target = material
            .textures
            .specular
            .get_or_insert_with(Default::default);
        override_texture(&mut target.factor, &source.factor);
        override_texture(&mut target.color, &source.color);
        target.samplers.apply_overrides(&source.samplers);
        target.coordinates.apply_overrides(&source.coordinates);
    }
    if let Some(source) = &textures.transmission {
        let target = material
            .textures
            .transmission
            .get_or_insert_with(Default::default);
        override_texture(&mut target.factor, &source.factor);
        target.samplers.apply_overrides(&source.samplers);
        target.coordinates.apply_overrides(&source.coordinates);
    }
    if let Some(source) = &textures.volume {
        let target = material
            .textures
            .volume
            .get_or_insert_with(Default::default);
        override_texture(&mut target.thickness, &source.thickness);
        target.samplers.apply_overrides(&source.samplers);
        target.coordinates.apply_overrides(&source.coordinates);
    }
    material
        .surface
        .validate_surface_layers(&material.textures)
        .map_err(|e| e.to_string())
}

fn override_texture(target: &mut Option<String>, value: &Option<String>) {
    if let Some(value) = value {
        *target = Some(value.clone());
    }
}
