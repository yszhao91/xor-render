//! 材质载荷冷映射唯一叶；原值不clamp，不改变继承或Alpha。
use super::{RenderMaterialSurface, RenderMaterialTextures};
use xor_asset::{MaterialParameterPayload, MaterialTexturePayload};
pub(super) fn map_surface(source: &MaterialParameterPayload) -> RenderMaterialSurface {
    let defaults = RenderMaterialSurface::default();
    RenderMaterialSurface {
        mask_coverage: source.mask_coverage.unwrap_or(defaults.mask_coverage),
        base_color: source.base_color.unwrap_or(defaults.base_color),
        metallic: source.metallic.unwrap_or(defaults.metallic),
        roughness: source.roughness.unwrap_or(defaults.roughness),
        emissive_color: source.emissive_color.unwrap_or(defaults.emissive_color),
        emissive_strength: source
            .emissive_strength
            .unwrap_or(defaults.emissive_strength),
        normal_scale: source.normal_scale.unwrap_or(defaults.normal_scale),
        occlusion_strength: source
            .occlusion_strength
            .unwrap_or(defaults.occlusion_strength),
        unlit: source.unlit.unwrap_or(defaults.unlit),
        double_sided: source.double_sided.unwrap_or(defaults.double_sided),
        alpha_mode: source.alpha_mode.unwrap_or(defaults.alpha_mode),
        alpha_cutoff: source.alpha_cutoff.unwrap_or(defaults.alpha_cutoff),
        ior: source.ior,
        anisotropy: source.anisotropy.map(|a| xor_asset::AnisotropyParameters {
            strength: a.strength.unwrap_or(0.0),
            rotation: a.rotation.unwrap_or(0.0),
        }),
        sheen: source.sheen.map(|h| xor_asset::SheenParameters {
            color: h.color.unwrap_or([0.0; 3]),
            roughness: h.roughness.unwrap_or(0.0),
        }),
        transmission: source
            .transmission
            .map(|t| xor_asset::TransmissionParameters {
                factor: t.factor.unwrap_or(0.0),
            }),
        volume: source.volume.map(|v| xor_asset::VolumeParameters {
            thickness: v.thickness.unwrap_or(0.0),
            attenuation_distance: v.attenuation_distance.unwrap_or_default(),
            attenuation_color: v.attenuation_color.unwrap_or([1.0; 3]),
        }),
        specular: source.specular.map(|s| xor_asset::SpecularParameters {
            factor: s.factor.unwrap_or(1.0),
            color: s.color.unwrap_or([1.0; 3]),
        }),
        // mapper不改变作者非法值；后续唯一validate仍可拒绝直接构造的非法payload。
        clearcoat: source.clearcoat.map(|c| xor_asset::ClearcoatParameters {
            factor: c.factor.unwrap_or(0.0),
            roughness: c.roughness.unwrap_or(0.0),
            normal_scale: c.normal_scale.unwrap_or(1.0),
        }),
    }
}

pub(super) fn map_textures(
    source: &MaterialTexturePayload,
    resolve_dependency: &impl Fn(&str) -> String,
) -> RenderMaterialTextures {
    let resolve = |value: &Option<String>| value.as_deref().map(resolve_dependency);
    RenderMaterialTextures {
        base_color: resolve(&source.base_color),
        normal: resolve(&source.normal),
        metallic_roughness: resolve(&source.metallic_roughness),
        occlusion: resolve(&source.occlusion),
        emissive: resolve(&source.emissive),
        samplers: source.samplers,
        coordinates: source.coordinates,
        anisotropy: source
            .anisotropy
            .as_ref()
            .map(|a| xor_asset::MaterialAnisotropyTextures {
                texture: resolve(&a.texture),
                samplers: a.samplers,
                coordinates: a.coordinates,
            }),
        sheen: source
            .sheen
            .as_ref()
            .map(|h| xor_asset::MaterialSheenTextures {
                color: resolve(&h.color),
                roughness: resolve(&h.roughness),
                samplers: h.samplers,
                coordinates: h.coordinates,
            }),
        specular: source
            .specular
            .as_ref()
            .map(|s| xor_asset::MaterialSpecularTextures {
                factor: resolve(&s.factor),
                color: resolve(&s.color),
                samplers: s.samplers,
                coordinates: s.coordinates,
            }),
        transmission: source.transmission.as_ref().map(|t| {
            xor_asset::MaterialTransmissionTextures {
                factor: resolve(&t.factor),
                samplers: t.samplers,
                coordinates: t.coordinates,
            }
        }),
        volume: source
            .volume
            .as_ref()
            .map(|v| xor_asset::MaterialVolumeTextures {
                thickness: resolve(&v.thickness),
                samplers: v.samplers,
                coordinates: v.coordinates,
            }),
        clearcoat: source
            .clearcoat
            .as_ref()
            .map(|c| xor_asset::MaterialClearcoatTextures {
                factor: resolve(&c.factor),
                roughness: resolve(&c.roughness),
                normal: resolve(&c.normal),
                samplers: c.samplers,
                coordinates: c.coordinates,
            }),
    }
}
