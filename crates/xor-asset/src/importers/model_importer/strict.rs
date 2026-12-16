//! 实际选中语义预检；未使用可选扩展/UV>=2不变成依赖。
use super::*;
use std::collections::BTreeSet;
pub(super) struct Used {
    pub materials: BTreeSet<usize>,
    pub buffers: BTreeSet<usize>,
    pub default_material: bool,
}
pub(super) fn required_extensions(json: &serde_json::Value) -> XorResult<()> {
    if let Some(required) = json["extensionsRequired"].as_array() {
        for name in required {
            if !matches!(
                name.as_str(),
                Some(
                    "KHR_texture_transform"
                        | "KHR_materials_clearcoat"
                        | "KHR_materials_ior"
                        | "KHR_materials_specular"
                        | "KHR_materials_transmission"
                        | "KHR_materials_volume"
                        | "KHR_materials_anisotropy"
                        | "KHR_materials_sheen"
                        | "KHR_materials_emissive_strength"
                )
            ) {
                return Err(XorError::message("Static模型不支持此required扩展"));
            }
        }
    }
    Ok(())
}
pub(super) fn selected(
    document: &gltf::Document,
    json: &serde_json::Value,
    selection: &scene::Selection,
    settings: &ModelImportSettings,
    textures: &[gltf::Texture<'_>],
) -> XorResult<Used> {
    let mut used = Used {
        materials: BTreeSet::new(),
        buffers: BTreeSet::new(),
        default_material: false,
    };
    for animation in document.animations() {
        for channel in animation.channels() {
            if !settings.dynamic && selection.nodes.contains(&channel.target().node().index()) {
                return Err(XorError::message("StaticUv0不支持作用选中节点的animation"));
            }
        }
    }
    for occurrence in &selection.items {
        let mesh = document
            .meshes()
            .nth(occurrence.mesh as usize)
            .expect("选择来自同document");
        if !settings.dynamic && mesh.weights().is_some() {
            return Err(XorError::message("StaticUv0不支持选中mesh的morph weights"));
        }
        for primitive in mesh.primitives() {
            let raw = &json["meshes"][mesh.index()]["primitives"][primitive.index()];
            if raw["extensions"].as_object().is_some_and(|v| !v.is_empty())
                || (!settings.dynamic && primitive.morph_targets().len() != 0)
            {
                return Err(XorError::message("StaticUv0不支持实际primitive扩展/morph"));
            }
            if settings.dynamic {
                morph::collect(&primitive, raw, &mut used.buffers)?;
            }
            let material = primitive.material();
            if settings.mask_coverage == crate::MaterialMaskCoverage::AreaHash
                && material.alpha_mode() == gltf::material::AlphaMode::Mask
                && primitive.get(&gltf::Semantic::Colors(0)).is_some()
            {
                return Err(XorError::message(
                    "面积AlphaHash首批不支持可变顶点颜色/alpha",
                ));
            }
            let raw_material = material
                .index()
                .map_or(&serde_json::Value::Null, |i| &json["materials"][i]);
            // KHR规范MUST：作者N+T或基础normalTexture；UV或coatNormal不能替代该资格。
            if raw_material
                .get("extensions")
                .and_then(|e| e.get("KHR_materials_anisotropy"))
                .is_some()
                && !(primitive.get(&gltf::Semantic::Normals).is_some()
                    && primitive.get(&gltf::Semantic::Tangents).is_some())
                && material.normal_texture().is_none()
            {
                return Err(XorError::message(
                    "各向异性primitive须作者NORMAL+TANGENT或基础normalTexture",
                ));
            }
            // 两槽同UV只是SHOULD，独立UV合法；TBN方向仍沿作者切线空间。
            let uses = coordinates::material_uses(&material, raw_material, textures)?;
            let mut present = [false; 2];
            let positions = primitive
                .get(&gltf::Semantic::Positions)
                .ok_or_else(|| XorError::message("模型缺少POSITION"))?;
            for (semantic, accessor) in primitive.attributes() {
                match semantic {
                    gltf::Semantic::TexCoords(2..) => {
                        return Err(XorError::message("StaticUv01不支持UV2或更高集合"));
                    }
                    gltf::Semantic::Joints(0..=1) | gltf::Semantic::Weights(0..=1)
                        if settings.dynamic => {}
                    gltf::Semantic::Colors(_)
                    | gltf::Semantic::Joints(_)
                    | gltf::Semantic::Weights(_) => {
                        return Err(XorError::message("StaticUv0不能丢弃COLOR/JOINTS/WEIGHTS"));
                    }
                    gltf::Semantic::TexCoords(set @ 0..=1) => {
                        present[set as usize] = true;
                        if !(accessor.data_type() == gltf::accessor::DataType::F32
                            || accessor.normalized()
                                && matches!(
                                    accessor.data_type(),
                                    gltf::accessor::DataType::U8 | gltf::accessor::DataType::U16
                                ))
                        {
                            return Err(XorError::message("UV0/UV1只支持F32或normalized U8/U16"));
                        }
                    }
                    _ => {}
                }
                if accessor.count() != positions.count() {
                    return Err(XorError::message("模型实际属性数量与POSITION不符"));
                }
                use gltf::accessor::{DataType, Dimensions};
                let valid = match semantic {
                    gltf::Semantic::Positions | gltf::Semantic::Normals => {
                        accessor.data_type() == DataType::F32
                            && accessor.dimensions() == Dimensions::Vec3
                            && !accessor.normalized()
                    }
                    gltf::Semantic::Tangents => {
                        accessor.data_type() == DataType::F32
                            && accessor.dimensions() == Dimensions::Vec4
                            && !accessor.normalized()
                    }
                    gltf::Semantic::TexCoords(0..=1) => accessor.dimensions() == Dimensions::Vec2,
                    gltf::Semantic::Joints(0..=1) if settings.dynamic => {
                        accessor.dimensions() == Dimensions::Vec4
                            && !accessor.normalized()
                            && matches!(accessor.data_type(), DataType::U8 | DataType::U16)
                    }
                    gltf::Semantic::Weights(0..=1) if settings.dynamic => {
                        accessor.dimensions() == Dimensions::Vec4
                            && (accessor.data_type() == DataType::F32 && !accessor.normalized()
                                || accessor.normalized()
                                    && matches!(accessor.data_type(), DataType::U8 | DataType::U16))
                    }
                    _ => false,
                };
                if !valid {
                    return Err(XorError::message("StaticUv0实际顶点属性类型不支持"));
                }
                accessor_buffer(&accessor, &mut used.buffers)?;
            }
            if let Some(accessor) = primitive.indices() {
                if !matches!(
                    accessor.data_type(),
                    gltf::accessor::DataType::U8
                        | gltf::accessor::DataType::U16
                        | gltf::accessor::DataType::U32
                ) || accessor.dimensions() != gltf::accessor::Dimensions::Scalar
                    || accessor.normalized()
                {
                    return Err(XorError::message("模型索引只接受unsigned scalar"));
                }
                accessor_buffer(&accessor, &mut used.buffers)?;
            }
            if uses
                .iter()
                .zip(present)
                .any(|(required, available)| *required && !available)
            {
                return Err(XorError::message("贴图表面缺少实际选中UV0/UV1"));
            }
            if let Some(index) = material.index() {
                used.materials.insert(index);
            } else {
                used.default_material = true;
            }
        }
    }
    for &index in &used.materials {
        let material = document.materials().nth(index).expect("来源material");
        let decoded = material::data(material, &json["materials"][index], textures)?;
        for reference in decoded.texture_references() {
            let image = document
                .images()
                .nth(reference.image as usize)
                .ok_or_else(|| XorError::message("图片来源索引无效"))?;
            if let gltf::image::Source::View { view, .. } = image.source() {
                used.buffers.insert(view.buffer().index());
            }
        }
    }
    Ok(used)
}
pub(super) fn accessor_buffer(
    accessor: &gltf::Accessor<'_>,
    buffers: &mut BTreeSet<usize>,
) -> XorResult<()> {
    if accessor.sparse().is_some() {
        return Err(XorError::message("StaticUv0不支持实际sparse accessor"));
    }
    let view = accessor
        .view()
        .ok_or_else(|| XorError::message("实际accessor缺bufferView"))?;
    let stride = view.stride().unwrap_or(accessor.size());
    let end = accessor
        .offset()
        .checked_add(
            stride
                .checked_mul(accessor.count().saturating_sub(1))
                .ok_or_else(source::budget_error)?,
        )
        .and_then(|n| n.checked_add(accessor.size()))
        .ok_or_else(source::budget_error)?;
    let view_end = view
        .offset()
        .checked_add(view.length())
        .ok_or_else(source::budget_error)?;
    if accessor.count() == 0
        || stride < accessor.size()
        || end > view.length()
        || view_end > view.buffer().length()
    {
        return Err(XorError::message("模型accessor实际范围越界"));
    }
    buffers.insert(view.buffer().index());
    Ok(())
}
