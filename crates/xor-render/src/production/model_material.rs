//! glTF typed材质到生产资产的唯一转换；局部图片引用由宿主解析稳定资源键。
use super::{RenderMaterialAsset, RenderMaterialSurface, RenderMaterialTextures};
use xor_asset::importers::model_importer::{MaterialData, ModelTextureReference};
use xor_base::{XorError, XorResult};
mod surface_layers;

/// 保留作者因子；resolver只接受同次typed模型的局部引用，不猜图片路径或占位字符串。
pub fn material_from_model(
    key: impl Into<String>,
    revision: u64,
    source: &MaterialData,
    mut resolve_texture: impl FnMut(&ModelTextureReference) -> XorResult<String>,
) -> XorResult<RenderMaterialAsset> {
    let mut resolve = |reference: &Option<ModelTextureReference>| {
        reference
            .as_ref()
            .map(|reference| {
                let key = resolve_texture(reference)?;
                if key.trim().is_empty() {
                    return Err(XorError::message("模型图片必须解析为非空稳定资源键"));
                }
                Ok(key)
            })
            .transpose()
    };
    // 基础模型材质没有父继承；默认描述省略，保持旧默认资源包的原版本/字节。
    let sampler = |r: &Option<ModelTextureReference>| {
        r.as_ref().map(|r| r.sampler).filter(|s| !s.is_default())
    };
    let coordinate = |r: &Option<ModelTextureReference>| {
        r.as_ref()
            .map(|r| r.uv_transform)
            .filter(|uv| !uv.is_default())
    };
    let clearcoat_textures = source
        .clearcoat
        .as_ref()
        .map(|c| -> XorResult<_> {
            Ok(xor_asset::MaterialClearcoatTextures {
                factor: resolve(&c.factor_texture)?,
                roughness: resolve(&c.roughness_texture)?,
                normal: resolve(&c.normal_texture)?,
                samplers: xor_asset::ClearcoatTextureSamplers::from_slots([
                    sampler(&c.factor_texture),
                    sampler(&c.roughness_texture),
                    sampler(&c.normal_texture),
                ]),
                coordinates: xor_asset::ClearcoatTextureCoordinates::from_slots([
                    coordinate(&c.factor_texture),
                    coordinate(&c.roughness_texture),
                    coordinate(&c.normal_texture),
                ]),
            })
        })
        .transpose()?;
    let specular_textures = source
        .specular
        .as_ref()
        .map(|s| -> XorResult<_> {
            Ok(xor_asset::MaterialSpecularTextures {
                factor: resolve(&s.factor_texture)?,
                color: resolve(&s.color_texture)?,
                samplers: xor_asset::SpecularTextureSamplers::from_slots([
                    sampler(&s.factor_texture),
                    sampler(&s.color_texture),
                ]),
                coordinates: xor_asset::SpecularTextureCoordinates::from_slots([
                    coordinate(&s.factor_texture),
                    coordinate(&s.color_texture),
                ]),
            })
        })
        .transpose()?;
    let transmission_textures = source
        .transmission
        .as_ref()
        .map(|t| -> XorResult<_> {
            Ok(xor_asset::MaterialTransmissionTextures {
                factor: resolve(&t.factor_texture)?,
                samplers: xor_asset::TransmissionTextureSamplers::from_slots([sampler(
                    &t.factor_texture,
                )]),
                coordinates: xor_asset::TransmissionTextureCoordinates::from_slots([coordinate(
                    &t.factor_texture,
                )]),
            })
        })
        .transpose()?;
    let volume_textures = source
        .volume
        .as_ref()
        .map(|v| -> XorResult<_> {
            Ok(xor_asset::MaterialVolumeTextures {
                thickness: resolve(&v.thickness_texture)?,
                samplers: xor_asset::VolumeTextureSamplers::from_slots([sampler(
                    &v.thickness_texture,
                )]),
                coordinates: xor_asset::VolumeTextureCoordinates::from_slots([coordinate(
                    &v.thickness_texture,
                )]),
            })
        })
        .transpose()?;
    let (anisotropy_textures, sheen_textures) = surface_layers::map(source, &mut resolve)?;
    let material = RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: key.into(),
        revision,
        label: source.name.clone(),
        surface: RenderMaterialSurface {
            base_color: source.base_color_factor,
            metallic: source.metallic_factor,
            roughness: source.roughness_factor,
            emissive_color: source.emissive_factor,
            // glTF因子已经包含发光幅度；零因子使用规范的零强度表示。
            emissive_strength: f32::from(source.emissive_factor.iter().any(|value| *value > 0.0)),
            normal_scale: source.normal_scale,
            occlusion_strength: source.occlusion_strength,
            double_sided: source.double_sided,
            alpha_mode: source.alpha_mode,
            alpha_cutoff: source.alpha_cutoff,
            mask_coverage: source.mask_coverage(),
            clearcoat: source.clearcoat.as_ref().map(|c| c.parameters),
            specular: source.specular.as_ref().map(|s| s.parameters),
            ior: source.ior,
            transmission: source.transmission.as_ref().map(|t| t.parameters),
            volume: source.volume.as_ref().map(|v| v.parameters),
            anisotropy: source.anisotropy.as_ref().map(|a| a.parameters),
            sheen: source.sheen.as_ref().map(|s| s.parameters),
            ..Default::default()
        },
        textures: RenderMaterialTextures {
            base_color: resolve(&source.base_color_texture)?,
            normal: resolve(&source.normal_texture)?,
            metallic_roughness: resolve(&source.metallic_roughness_texture)?,
            occlusion: resolve(&source.occlusion_texture)?,
            emissive: resolve(&source.emissive_texture)?,
            clearcoat: clearcoat_textures,
            specular: specular_textures,
            transmission: transmission_textures,
            volume: volume_textures,
            anisotropy: anisotropy_textures,
            sheen: sheen_textures,
            coordinates: xor_asset::MaterialTextureCoordinates::from_slots([
                coordinate(&source.base_color_texture),
                coordinate(&source.normal_texture),
                coordinate(&source.metallic_roughness_texture),
                coordinate(&source.occlusion_texture),
                coordinate(&source.emissive_texture),
            ]),
            samplers: xor_asset::MaterialTextureSamplers::from_slots([
                sampler(&source.base_color_texture),
                sampler(&source.normal_texture),
                sampler(&source.metallic_roughness_texture),
                sampler(&source.occlusion_texture),
                sampler(&source.emissive_texture),
            ]),
        },
    };
    material
        .validate()
        .map_err(|error| XorError::message(format!("模型材质映射失败：{error}")))?;
    Ok(material)
}

#[cfg(test)]
mod tests;
