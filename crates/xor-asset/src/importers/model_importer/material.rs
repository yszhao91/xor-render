//! 保留作者索引、规范默认材质和实际五槽三角色；不生成占位字符串。
use super::*;
use crate::{TextureAlphaFilter, TextureMipRecipe as Recipe, TextureNormalY};
use std::collections::BTreeSet;
mod alpha_recipe;
mod mask_probability;
pub(super) use alpha_recipe::is_coverage;
pub(super) use mask_probability::apply as apply_mask_probability;
pub(super) fn collect(
    document: &gltf::Document,
    json: &serde_json::Value,
    used: &BTreeSet<usize>,
    default: bool,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Vec<MaterialData>> {
    let mut result = Vec::new();
    for &index in used {
        result.push(data(
            document.materials().nth(index).expect("索引来自primitive"),
            &json["materials"][index],
            textures,
        )?);
    }
    if default {
        result.push(MaterialData {
            name: "glTF Default".into(),
            anisotropy: None,
            sheen: None,
            clearcoat: None,
            ior: None,
            specular: None,
            transmission: None,
            volume: None,
            source_index: None,
            base_color_texture: None,
            metallic_roughness_texture: None,
            normal_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            base_color_factor: [1.0; 4],
            metallic_factor: 1.0,
            roughness_factor: 1.0,
            emissive_strength: None,
            emissive_factor: [0.0; 3],
            double_sided: false,
            alpha_mode: super::super::MaterialAlphaMode::Opaque,
            alpha_cutoff: 0.5,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
        });
    }
    Ok(result)
}
pub(super) fn data(
    m: gltf::Material<'_>,
    raw: &serde_json::Value,
    textures: &[gltf::Texture<'_>],
) -> XorResult<MaterialData> {
    super::material_extensions::validate_selected(raw)?;
    let clearcoat = super::clearcoat::parse(raw, textures)?;
    let ior = super::specular::ior(raw)?;
    let specular = super::specular::parse(raw, textures)?;
    let transmission = super::glass::transmission(raw, textures)?;
    let volume = super::glass::volume(raw, textures)?;
    let p = m.pbr_metallic_roughness();
    let color = Recipe::Color {
        alpha: TextureAlphaFilter::Independent,
    };
    let base_color_texture = p
        .base_color_texture()
        .map(|i| {
            reference(
                i.texture(),
                i.tex_coord(),
                alpha_recipe::base_color_recipe(&m)?,
                &raw["pbrMetallicRoughness"]["baseColorTexture"],
            )
        })
        .transpose()?;
    let metallic_roughness_texture = p
        .metallic_roughness_texture()
        .map(|i| {
            reference(
                i.texture(),
                i.tex_coord(),
                Recipe::LinearData,
                &raw["pbrMetallicRoughness"]["metallicRoughnessTexture"],
            )
        })
        .transpose()?;
    let normal_texture = m
        .normal_texture()
        .map(|i| {
            reference(
                i.texture(),
                i.tex_coord(),
                Recipe::TangentNormal {
                    source_y: TextureNormalY::Positive,
                },
                &raw["normalTexture"],
            )
        })
        .transpose()?;
    let occlusion_texture = m
        .occlusion_texture()
        .map(|i| {
            reference(
                i.texture(),
                i.tex_coord(),
                Recipe::LinearData,
                &raw["occlusionTexture"],
            )
        })
        .transpose()?;
    let emissive_texture = m
        .emissive_texture()
        .map(|i| reference(i.texture(), i.tex_coord(), color, &raw["emissiveTexture"]))
        .transpose()?;
    let result = MaterialData {
        anisotropy: super::surface_layers::anisotropy::parse(raw, textures)?,
        sheen: super::surface_layers::sheen::parse(raw, textures)?,
        clearcoat,
        ior,
        specular,
        transmission,
        volume,
        name: m.name().unwrap_or("Unnamed").into(),
        source_index: m.index().map(|i| i as u32),
        base_color_texture,
        metallic_roughness_texture,
        normal_texture,
        occlusion_texture,
        emissive_texture,
        base_color_factor: p.base_color_factor(),
        metallic_factor: p.metallic_factor(),
        roughness_factor: p.roughness_factor(),
        emissive_strength: material_extensions::emissive_strength(raw)?,
        emissive_factor: m.emissive_factor(),
        double_sided: m.double_sided(),
        alpha_mode: match m.alpha_mode() {
            gltf::material::AlphaMode::Opaque => super::super::MaterialAlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => super::super::MaterialAlphaMode::Mask,
            gltf::material::AlphaMode::Blend => super::super::MaterialAlphaMode::Blend,
        },
        alpha_cutoff: m.alpha_cutoff().unwrap_or(0.5),
        normal_scale: m.normal_texture().map_or(1.0, |i| i.scale()),
        occlusion_strength: m.occlusion_texture().map_or(1.0, |i| i.strength()),
    };
    validate(&result)?;
    Ok(result)
}
pub(super) fn validate(m: &MaterialData) -> XorResult<()> {
    if !m
        .base_color_factor
        .iter()
        .chain(&m.emissive_factor)
        .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        || ![m.metallic_factor, m.roughness_factor, m.occlusion_strength]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        || m.emissive_strength
            .is_some_and(|v| !v.is_finite() || v < 0.0)
        || !m.normal_scale.is_finite()
        || !m.alpha_cutoff.is_finite()
        || m.alpha_cutoff < 0.0
    {
        return Err(XorError::message("模型材质因子不符合实际有限Surface合同"));
    }
    if let Some(coat) = &m.clearcoat {
        coat.validate()?;
    }
    if let Some(ior) = m.ior {
        crate::validate_material_ior(ior)?;
    }
    if let Some(s) = &m.specular {
        s.validate()?;
    }
    if let Some(t) = &m.transmission {
        t.validate()?;
    }
    if let Some(v) = &m.volume {
        v.validate()?;
    }
    if let Some(v) = &m.anisotropy {
        v.validate()?;
    }
    if let Some(v) = &m.sheen {
        v.validate()?;
    }
    for r in m.texture_references() {
        r.validate()?;
    }
    alpha_recipe::validate_material(m)?;
    Ok(())
}
pub(super) fn reference(
    texture: gltf::Texture<'_>,
    coord: u32,
    recipe: Recipe,
    raw: &serde_json::Value,
) -> XorResult<ModelTextureReference> {
    let uv_transform = super::coordinates::parse(coord, raw)?;
    let sampler = super::sampler::descriptor(texture.sampler());
    // 纹理对象扩展由未裁剪原JSON在images准备时复核，不能靠crate feature静默丢掉。
    Ok(ModelTextureReference {
        image: texture.source().index() as u32,
        recipe,
        sampler,
        uv_transform,
    })
}
