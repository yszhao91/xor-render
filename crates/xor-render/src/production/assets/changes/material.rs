//! 材质描述按完整作者字段比较；浮点保位身份，None和显式重置分别保留。
use crate::production::{
    RenderMaterialAsset, RenderMaterialInstanceAsset, RenderMaterialOverrides,
    RenderMaterialSurface,
};
#[path = "material/layers.rs"]
mod layers;
#[path = "material/textures.rs"]
mod textures;

pub(super) fn same(a: &RenderMaterialAsset, b: &RenderMaterialAsset) -> bool {
    let RenderMaterialAsset {
        key,
        revision,
        label,
        program,
        surface,
        textures,
        named_parameters,
    } = a;
    key == &b.key
        && revision == &b.revision
        && label == &b.label
        && program == &b.program
        && named_parameters == &b.named_parameters
        && surface_same(surface, &b.surface)
        && textures::same(textures, &b.textures)
}

pub(super) fn instance_same(
    a: &RenderMaterialInstanceAsset,
    b: &RenderMaterialInstanceAsset,
) -> bool {
    let RenderMaterialInstanceAsset {
        key,
        revision,
        label,
        parent,
        overrides,
    } = a;
    key == &b.key
        && revision == &b.revision
        && label == &b.label
        && parent == &b.parent
        && overrides_same(overrides, &b.overrides)
}

fn surface_same(a: &RenderMaterialSurface, b: &RenderMaterialSurface) -> bool {
    let RenderMaterialSurface {
        base_color,
        metallic,
        roughness,
        emissive_color,
        emissive_strength,
        normal_scale,
        occlusion_strength,
        unlit,
        double_sided,
        alpha_mode,
        alpha_cutoff,
        mask_coverage,
        clearcoat,
        specular,
        ior,
        transmission,
        volume,
        anisotropy,
        sheen,
    } = *a;
    base_color.map(f32::to_bits) == b.base_color.map(f32::to_bits)
        && [
            metallic,
            roughness,
            emissive_strength,
            normal_scale,
            occlusion_strength,
            alpha_cutoff,
        ]
        .map(f32::to_bits)
            == [
                b.metallic,
                b.roughness,
                b.emissive_strength,
                b.normal_scale,
                b.occlusion_strength,
                b.alpha_cutoff,
            ]
            .map(f32::to_bits)
        && emissive_color.map(f32::to_bits) == b.emissive_color.map(f32::to_bits)
        && unlit == b.unlit
        && double_sided == b.double_sided
        && alpha_mode == b.alpha_mode
        && mask_coverage == b.mask_coverage
        && clearcoat.map(layers::clearcoat) == b.clearcoat.map(layers::clearcoat)
        && specular.map(layers::specular) == b.specular.map(layers::specular)
        && ior.map(f32::to_bits) == b.ior.map(f32::to_bits)
        && transmission.map(layers::transmission) == b.transmission.map(layers::transmission)
        && volume.map(layers::volume) == b.volume.map(layers::volume)
        && anisotropy.map(layers::anisotropy) == b.anisotropy.map(layers::anisotropy)
        && sheen.map(layers::sheen) == b.sheen.map(layers::sheen)
}

fn overrides_same(a: &RenderMaterialOverrides, b: &RenderMaterialOverrides) -> bool {
    let RenderMaterialOverrides {
        named_parameters,
        base_color,
        metallic,
        roughness,
        emissive_color,
        emissive_strength,
        normal_scale,
        occlusion_strength,
        unlit,
        double_sided,
        alpha_mode,
        alpha_cutoff,
        mask_coverage,
        textures,
        clearcoat,
        specular,
        ior,
        transmission,
        volume,
        anisotropy,
        sheen,
        program,
    } = a;
    base_color.map(|v| v.map(f32::to_bits)) == b.base_color.map(|v| v.map(f32::to_bits))
        && [
            *metallic,
            *roughness,
            *emissive_strength,
            *normal_scale,
            *occlusion_strength,
            *alpha_cutoff,
        ]
        .map(|value| value.map(f32::to_bits))
            == [
                b.metallic,
                b.roughness,
                b.emissive_strength,
                b.normal_scale,
                b.occlusion_strength,
                b.alpha_cutoff,
            ]
            .map(|value| value.map(f32::to_bits))
        && emissive_color.map(|v| v.map(f32::to_bits))
            == b.emissive_color.map(|v| v.map(f32::to_bits))
        && unlit == &b.unlit
        && double_sided == &b.double_sided
        && alpha_mode == &b.alpha_mode
        && mask_coverage == &b.mask_coverage
        && program == &b.program
        && named_parameters == &b.named_parameters
        && textures::same(textures, &b.textures)
        && clearcoat.map(layers::clearcoat_override) == b.clearcoat.map(layers::clearcoat_override)
        && specular.map(layers::specular_override) == b.specular.map(layers::specular_override)
        && ior.map(f32::to_bits) == b.ior.map(f32::to_bits)
        && transmission.map(layers::transmission_override)
            == b.transmission.map(layers::transmission_override)
        && volume.map(layers::volume_override) == b.volume.map(layers::volume_override)
        && anisotropy.map(layers::anisotropy_override)
            == b.anisotropy.map(layers::anisotropy_override)
        && sheen.map(layers::sheen_override) == b.sheen.map(layers::sheen_override)
}
