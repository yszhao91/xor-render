//! 同次未来纹理的采样修正与作者语义必须一起消费。
use super::coating::validate_coating_sources;
use super::specular::validate_specular_sources;
use super::MaterialGpuCache;
use crate::canvas_wgpu::{scene::mesh::SceneBatch, CanvasRenderError};
use std::collections::HashMap;
use xor_asset::TextureMipProvenance;

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct TextureQualityView<'a> {
    pub(in crate::canvas_wgpu) textures: &'a [crate::production::MaterialGraphTexture],
    pub(in crate::canvas_wgpu) sampling_metadata:
        &'a HashMap<String, super::super::textures::TextureSamplingMetadata>,
    pub(in crate::canvas_wgpu) mip_provenances: &'a HashMap<String, TextureMipProvenance>,
    pub(in crate::canvas_wgpu) normal_statistics_flags: &'a HashMap<String, u32>,
}

/// 只在冷绑定计划遍历真实批次；稳定帧不新增对象扫描或hash。
pub(super) fn validate_usage(
    cache: Option<&MaterialGpuCache>,
    batches: &[SceneBatch],
    future: Option<TextureQualityView<'_>>,
) -> Result<(), CanvasRenderError> {
    for batch in batches {
        let base_provenance = batch
            .material
            .textures
            .base_color
            .as_deref()
            .and_then(|key| match future {
                Some(view) => view.mip_provenances.get(key).copied(),
                None => cache.and_then(|c| c.textures.mip_provenance(key)),
            });
        super::super::alpha_coverage::validate_material(&batch.material, base_provenance)?;
        super::terrain_atlas::validate(&batch.material, cache, future)?;
        validate_coating_sources(&batch.material.textures, cache, future)?;
        validate_specular_sources(&batch.material.textures, cache, future)?;
        super::surface_layers::validation::validate(&batch.material.textures, cache, future)?;
        super::glass::validate_glass_sources(&batch.material.textures, cache, future)?;
        let names = batch.material.textures.texture_name_slots();
        let coat: [xor_asset::TextureSamplerDescriptor; 3] = batch
            .material
            .textures
            .clearcoat
            .as_ref()
            .map(|c| c.samplers.resolved())
            .unwrap_or_default();
        let spec = batch
            .material
            .textures
            .specular
            .as_ref()
            .map(|s| s.samplers.resolved())
            .unwrap_or_default();
        let glass = [
            batch
                .material
                .textures
                .transmission
                .as_ref()
                .map(|v| v.samplers.resolved()[0])
                .unwrap_or_default(),
            batch
                .material
                .textures
                .volume
                .as_ref()
                .map(|v| v.samplers.resolved()[0])
                .unwrap_or_default(),
        ];
        let samplers = batch
            .material
            .textures
            .samplers
            .resolved()
            .into_iter()
            .chain(coat)
            .chain(spec)
            .chain(glass)
            .chain(batch.material_key.layers.samplers);
        for (name, sampler) in names.into_iter().zip(samplers) {
            let Some(key) = name else { continue };
            let first = match future {
                Some(view) => view.sampling_metadata.get(key).map(|v| v.source_mips[3]),
                None => cache.and_then(|c| c.textures.first_source_mip(key)),
            }
            .unwrap_or(0);
            if !sampler.uses_mipmaps() && first != 0 {
                return Err(CanvasRenderError::InvalidTextureResidency {
                    texture_key: key.into(),
                    reason: "无mip过滤必须驻留作者level0，当前显式尾质量不能满足",
                });
            }
        }
        crate::production::validate_material_texture_mip_usage(&batch.material.textures, |key| {
            match future {
                Some(view) => view.mip_provenances.get(key).copied(),
                None => cache.and_then(|cache| cache.textures.mip_provenance(key)),
            }
        })
        .map_err(|error| CanvasRenderError::InvalidTextureMipProvenance {
            texture_key: error.texture_key,
            reason: format!("{}：{}", error.slot, error.reason),
        })?;
    }
    Ok(())
}
