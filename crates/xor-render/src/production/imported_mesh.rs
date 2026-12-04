//! 已Cook模型到渲染资产的冷映射；不以常量补齐损坏的法线/切线。
use xor_asset::importers::model_importer::ModelData;
use xor_base::{XorError, XorResult};

use super::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh};
mod animation;

/// 映射所有基元，保留硬边/UV缝和材质槽；错误输入不会部分发布。
pub fn mesh_from_model(
    key: String,
    revision: u64,
    model: &ModelData,
) -> XorResult<RenderMeshAsset> {
    // Cook只保存实际使用材料；source_index可稀疏/无序，绝不是Vec位置。
    let mut source_materials = std::collections::BTreeMap::new();
    for material in &model.materials {
        if material
            .source_index
            .is_some_and(|i| i >= model.source_material_count)
            || source_materials
                .insert(material.source_index, material)
                .is_some()
        {
            return Err(XorError::message("模型源材质ID越界或重复，必须重新导入"));
        }
    }
    let mut animation = animation::ImportedAnimation::new(model)?;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let has_uv1 = model
        .meshes
        .iter()
        .any(|mesh| !mesh.vertices.uv1.is_empty());
    let mut uv1 = Vec::new();
    let mut submeshes = Vec::new();
    let overflow = || XorError::message("模型合并顶点、索引或材质槽超过u32范围");
    for mesh in &model.meshes {
        let source = &mesh.vertices;
        let source_id = mesh
            .material_index
            .map(u32::try_from)
            .transpose()
            .map_err(|_| overflow())?;
        let source_material = source_materials.get(&source_id);
        if mesh.material_index.is_some() && source_material.is_none() {
            return Err(XorError::message("模型已用源材质ID没有同版Cook材料"));
        }
        let count = source.positions.len();
        if count == 0
            || source.normals.len() != count
            || source.tangents.len() != count
            || source.uvs.len() != count
            || !source.uv1.is_empty() && source.uv1.len() != count
            || mesh.indices.iter().any(|&index| index as usize >= count)
        {
            return Err(XorError::message(
                "模型基元属性不完整或局部索引越界，必须重新导入",
            ));
        }
        for (normal, tangent) in source.normals.iter().zip(&source.tangents) {
            let n2 = normal.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
            let t2 = tangent[..3]
                .iter()
                .map(|v| f64::from(*v).powi(2))
                .sum::<f64>();
            let dot = normal
                .iter()
                .zip(tangent)
                .map(|(n, t)| f64::from(*n) * f64::from(*t))
                .sum::<f64>();
            if !n2.is_finite()
                || !t2.is_finite()
                || (n2 - 1.0).abs() > 0.01
                || (t2 - 1.0).abs() > 0.01
                || dot.abs() > 0.01
                || tangent[3].abs() != 1.0
            {
                return Err(XorError::message("模型Cook法线/切线空间无效，必须重新导入"));
            }
        }
        let vertex_base = u32::try_from(vertices.len()).map_err(|_| overflow())?;
        let index_start = u32::try_from(indices.len()).map_err(|_| overflow())?;
        let index_count = u32::try_from(mesh.indices.len()).map_err(|_| overflow())?;
        u32::try_from(count)
            .map_err(|_| overflow())?
            .checked_add(vertex_base)
            .ok_or_else(overflow)?;
        index_start.checked_add(index_count).ok_or_else(overflow)?;
        vertices.extend((0..count).map(|index| RenderMeshVertex {
            position: source.positions[index],
            normal: source.normals[index],
            uv: source.uvs[index],
            tangent: source.tangents[index],
        }));
        if has_uv1 {
            // 无第二集合的基元只在整合bank保留占位；实际使用资格在下文独立检查。
            if source.uv1.is_empty() {
                uv1.extend(std::iter::repeat_n([0.0; 2], count));
            } else {
                uv1.extend_from_slice(&source.uv1);
            }
        }
        if let Some(animation) = &mut animation {
            animation.push(
                mesh,
                vertex_base,
                u32::try_from(count).map_err(|_| overflow())?,
            )?;
        }
        indices.extend(mesh.indices.iter().map(|index| vertex_base + *index));
        submeshes.push(RenderSubmesh {
            primitive: Default::default(),
            volume_transform: mesh.volume_transform,
            edge_indices: None,
            uv1_available: !source.uv1.is_empty(),
            tangent_tex_coord: source_material
                .and_then(|m| m.tangent_texture_reference())
                .map_or(0, |r| r.uv_transform.tex_coord),
            index_start,
            index_count,
            // 无材质使用独立规范默认槽；不能与作者material0或Xor Inline默认混淆。
            material_slot: match mesh.material_index {
                Some(index) if index < model.source_material_count as usize => {
                    u32::try_from(index).map_err(|_| overflow())?
                }
                Some(_) => return Err(XorError::message("模型源材质索引越界，必须重新导入")),
                None => model.source_material_count,
            },
            default_material: Some(mesh.material_index.map_or_else(
                || format!("{key}#material:default"),
                |index| format!("{key}#material:{index}"),
            )),
        });
    }
    let asset = RenderMeshAsset {
        animation: animation.map(animation::ImportedAnimation::finish),
        key,
        revision,
        vertices: vertices.into(),
        indices: indices.into(),
        uv1: has_uv1.then(|| uv1.into()),
        submeshes,
    };
    asset
        .validate()
        .map_err(|error| XorError::message(format!("模型渲染映射失败：{error}")))?;
    Ok(asset)
}

#[cfg(test)]
mod tests;
