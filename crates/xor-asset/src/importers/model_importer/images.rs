//! 一张源图片只解码一次；作者链不变，显式法线矩来自同一原RGBA捕获。
use super::super::{texture_filter::FilterPlan, texture_importer::TextureImportSettings};
use super::*;
use crate::{TextureMipBuildLimits, TextureMipRecipe, TextureNormalStatistics};
use image::ImageDecoder;
use std::{collections::BTreeMap, io::Cursor};
pub(super) fn collect(
    importer: &ModelImporter,
    capture: &mut source::CapturedSource,
    parsed: &source::ParsedSource,
    buffers: &[gltf::buffer::Data],
    materials: &[MaterialData],
    settings: &ModelImportSettings,
    (geometry_bytes, directory_bytes, dynamic_bytes, dynamic_wire): (u64, u64, u64, u64),
) -> XorResult<Vec<ModelImageAsset>> {
    validate_textures(&parsed.json, materials)?;
    let mut roles = BTreeMap::<u32, BTreeMap<String, TextureMipRecipe>>::new();
    for reference in materials.iter().flat_map(MaterialData::texture_references) {
        roles.entry(reference.image).or_default().insert(
            reference.recipe.metadata_value().expect("已验证角色"),
            reference.recipe,
        );
    }
    let mut result = Vec::new();
    let mut output = geometry_bytes;
    for (index, recipes) in roles {
        let image = parsed
            .gltf
            .document
            .images()
            .nth(index as usize)
            .ok_or_else(|| XorError::message("模型实际图片索引无效"))?;
        if parsed.json["images"][index as usize]["extensions"]
            .as_object()
            .is_some_and(|e| !e.is_empty())
        {
            return Err(XorError::message("模型不支持实际图片扩展"));
        }
        let (encoded, mime) = match image.source() {
            gltf::image::Source::Uri { uri, mime_type } => {
                let (bytes, data_mime) = capture.uri(uri, None)?;
                if mime_type.is_some() && data_mime.as_deref().is_some_and(|m| Some(m) != mime_type)
                {
                    return Err(XorError::message("模型图片声明与data MIME不符"));
                }
                (bytes, mime_type.map(str::to_string).or(data_mime))
            }
            gltf::image::Source::View { view, mime_type } => {
                let bytes = buffers
                    .get(view.buffer().index())
                    .ok_or_else(|| XorError::message("图片buffer不存在"))?
                    .0
                    .as_slice();
                let end = view
                    .offset()
                    .checked_add(view.length())
                    .ok_or_else(source::budget_error)?;
                let slice = bytes
                    .get(view.offset()..end)
                    .ok_or_else(|| XorError::message("图片bufferView越界"))?;
                capture.check_temp(slice.len() as u64)?;
                (source::fallible_copy(slice)?, Some(mime_type.into()))
            }
        };
        let format = image::guess_format(&encoded).map_err(source::io_error)?;
        let expected = match format {
            image::ImageFormat::Png => "image/png",
            image::ImageFormat::Jpeg => "image/jpeg",
            _ => return Err(XorError::message("StaticUv0只支持实际8bit PNG/JPEG")),
        };
        if mime.as_deref().is_some_and(|m| m != expected) {
            return Err(XorError::message("模型图片MIME与原件格式不符"));
        }
        let mut reader = image::ImageReader::with_format(Cursor::new(&encoded), format);
        let mut native_limits = image::Limits::no_limits();
        native_limits.max_alloc = Some(capture.limits.max_working_bytes);
        reader.limits(native_limits);
        let decoder = reader.into_decoder().map_err(source::io_error)?;
        if !matches!(
            decoder.color_type(),
            image::ColorType::L8
                | image::ColorType::La8
                | image::ColorType::Rgb8
                | image::ColorType::Rgba8
        ) {
            return Err(XorError::message("模型图片不能将16bit/HDR截为8bit"));
        }
        let (width, height) = decoder.dimensions();
        let rgba = u64::from(width)
            .checked_mul(height.into())
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(source::budget_error)?;
        let native = decoder.total_bytes();
        let captured = capture
            .captured_bytes()
            .checked_add(directory_bytes)
            .and_then(|n| n.checked_add(dynamic_bytes))
            .and_then(|n| n.checked_add(encoded.len() as u64))
            .and_then(|n| n.checked_add(buffers.iter().map(|b| b.0.len() as u64).sum::<u64>()))
            .and_then(|n| n.checked_add(parsed.gltf.blob.as_ref().map_or(0, |b| b.len() as u64)))
            .ok_or_else(source::budget_error)?;
        if captured
            .checked_add(output)
            .and_then(|n| n.checked_add(native))
            .and_then(|n| n.checked_add(rgba))
            .ok_or_else(source::budget_error)?
            > capture.limits.max_working_bytes
        {
            return Err(source::budget_error());
        }
        let limits = TextureMipBuildLimits {
            max_decoded_bytes: capture.limits.max_working_bytes,
            max_working_bytes: capture.limits.max_working_bytes,
        };
        let mut pending = Vec::new();
        let mut projected = output;
        for &recipe in recipes.values() {
            let s = TextureImportSettings {
                format: settings.texture_format,
                max_size: settings.texture_max_size,
                srgb: matches!(recipe, TextureMipRecipe::Color { .. }),
                mip_recipe: recipe,
                normal_statistics: if matches!(recipe, TextureMipRecipe::TangentNormal { .. }) {
                    settings.normal_statistics
                } else {
                    TextureNormalStatistics::Disabled
                },
                ..Default::default()
            };
            let plan = FilterPlan::new([width, height], rgba, &s, limits)?;
            // 原FilterPlan含真实统计两面/单面copy/wire；source和已接受用途仍联合收费。
            let peak = captured
                .checked_add(projected)
                .and_then(|n| n.checked_add(rgba))
                .and_then(|n| n.checked_add(plan.working_peak_bytes))
                .ok_or_else(source::budget_error)?;
            projected = projected
                .checked_add(plan.wire_bytes)
                .ok_or_else(source::budget_error)?;
            if peak > capture.limits.max_working_bytes
                || projected
                    .checked_add(dynamic_wire)
                    .ok_or_else(source::budget_error)?
                    > capture.limits.max_output_bytes
            {
                return Err(source::budget_error());
            }
            pending.push(s);
        }
        let rgba = image::DynamicImage::from_decoder(decoder)
            .map_err(source::io_error)?
            .into_rgba8();
        if rgba.dimensions() != (width, height) {
            return Err(XorError::message("图片实际尺寸与计划不符"));
        }
        for s in pending {
            let texture =
                importer
                    .textures
                    .payload_from_rgba(rgba.as_raw(), width, height, &s, limits)?;
            result.push(ModelImageAsset {
                image: index,
                recipe: s.mip_recipe,
                texture,
            });
        }
        capture.retain(
            projected
                .checked_sub(output)
                .ok_or_else(source::budget_error)?,
        )?;
        output = projected;
    }
    Ok(result)
}
fn validate_textures(json: &serde_json::Value, materials: &[MaterialData]) -> XorResult<()> {
    for material in materials {
        let Some(index) = material.source_index else {
            continue;
        };
        let m = &json["materials"][index as usize];
        for info in [
            &m["pbrMetallicRoughness"]["baseColorTexture"],
            &m["pbrMetallicRoughness"]["metallicRoughnessTexture"],
            &m["normalTexture"],
            &m["occlusionTexture"],
            &m["emissiveTexture"],
            &m["extensions"]["KHR_materials_clearcoat"]["clearcoatTexture"],
            &m["extensions"]["KHR_materials_clearcoat"]["clearcoatRoughnessTexture"],
            &m["extensions"]["KHR_materials_clearcoat"]["clearcoatNormalTexture"],
            &m["extensions"]["KHR_materials_specular"]["specularTexture"],
            &m["extensions"]["KHR_materials_specular"]["specularColorTexture"],
            &m["extensions"]["KHR_materials_transmission"]["transmissionTexture"],
            &m["extensions"]["KHR_materials_volume"]["thicknessTexture"],
            &m["extensions"]["KHR_materials_anisotropy"]["anisotropyTexture"],
            &m["extensions"]["KHR_materials_sheen"]["sheenColorTexture"],
            &m["extensions"]["KHR_materials_sheen"]["sheenRoughnessTexture"],
        ] {
            if let Some(texture) = info["index"].as_u64() {
                if json["textures"][texture as usize]["extensions"]
                    .as_object()
                    .is_some_and(|e| !e.is_empty())
                {
                    return Err(XorError::message("StaticUv0不支持实际纹理对象扩展"));
                }
            }
        }
    }
    Ok(())
}
