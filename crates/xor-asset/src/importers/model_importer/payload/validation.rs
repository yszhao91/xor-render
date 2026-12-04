//! typed输入和解码输出同一语义权威；完整冷边界才扫作者链。
use super::*;
use std::collections::{BTreeMap, BTreeSet};
pub(in crate::importers::model_importer) fn validate(
    model: &ModelData,
    limits: ModelImportLimits,
) -> XorResult<()> {
    let records = model
        .meshes
        .len()
        .checked_add(model.materials.len())
        .and_then(|n| n.checked_add(model.images.len()))
        .ok_or_else(source::budget_error)?;
    if records as u64 > limits.max_records.into()
        || u64::from(model.source_material_count) > limits.max_records.into()
    {
        return Err(source::budget_error());
    }
    if (model.source_kind != ModelSourceKind::MeshLibrary) != model.selected_scene.is_some() {
        return Err(fail("scene/source_kind不一致"));
    }
    skin::validate(model, limits)?;
    let mut names = 0u64;
    let mut bytes = 0u64;
    let mut material_keys = BTreeMap::new();
    let mut used_materials = BTreeSet::new();
    let mut image_keys = BTreeSet::new();
    for m in &model.materials {
        material::validate(m)?;
        names = checked_add(names, m.name.len() as u64)?;
        if m.source_index
            .is_some_and(|i| i >= model.source_material_count)
            || material_keys.insert(m.source_index, m).is_some()
        {
            return Err(fail("材质原索引越界/重复"));
        }
        for r in m.texture_references() {
            image_keys.insert((r.image, r.recipe.metadata_value().expect("已验证角色")));
        }
    }
    let mut actual_images = BTreeSet::new();
    for image in &model.images {
        let reference = ModelTextureReference {
            image: image.image,
            recipe: image.recipe,
            sampler: Default::default(),
            uv_transform: Default::default(),
        };
        reference.validate()?;
        if !actual_images.insert((image.image, image.recipe.metadata_value().expect("已验证"))) {
            return Err(fail("同图片角色重复"));
        }
        image.texture.validate()?;
        if image
            .texture
            .mip_provenance
            .is_none_or(|p| p.recipe() != image.recipe)
            || image.texture.srgb != matches!(image.recipe, crate::TextureMipRecipe::Color { .. })
        {
            return Err(fail("图片配方/来源/sRGB不一致"));
        }
        bytes = checked_add(bytes, texture_bytes(&image.texture)?)?;
    }
    if image_keys != actual_images {
        return Err(fail("图片bank与实际五槽闭包不一致"));
    }
    for mesh in &model.meshes {
        mesh.tangent_diagnostics.validate(mesh.indices.len())?;
        super::super::morph::validate_model_morph_targets(
            &mesh.morph_targets,
            mesh.vertices.positions.len(),
        )?;
        if !mesh.morph_targets.is_empty() {
            bytes = checked_add(
                bytes,
                super::super::morph::encoded_model_morph_targets_byte_len(
                    &mesh.morph_targets,
                    mesh.vertices.positions.len(),
                    limits,
                )?,
            )?;
        }
        names = checked_add(names, mesh.name.len() as u64)?;
        let count = mesh.vertices.positions.len();
        if count == 0
            || count > u32::MAX as usize
            || [
                mesh.vertices.normals.len(),
                mesh.vertices.tangents.len(),
                mesh.vertices.uvs.len(),
            ]
            .iter()
            .any(|&n| n != count)
            || (!mesh.vertices.uv1.is_empty() && mesh.vertices.uv1.len() != count)
            || mesh.indices.is_empty()
            || !mesh.indices.len().is_multiple_of(3)
            || mesh.indices.iter().any(|&i| i as usize >= count)
        {
            return Err(fail("typed几何数量/索引无效"));
        }
        if mesh
            .vertices
            .positions
            .iter()
            .flatten()
            .chain(mesh.vertices.normals.iter().flatten())
            .chain(mesh.vertices.tangents.iter().flatten())
            .chain(mesh.vertices.uvs.iter().flatten())
            .chain(mesh.vertices.uv1.iter().flatten())
            .any(|f| !f.is_finite())
        {
            return Err(fail("typed几何包含非有限值"));
        }
        for (n, t) in mesh.vertices.normals.iter().zip(&mesh.vertices.tangents) {
            let nl = n.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
            let tl = t[..3].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
            let dot = n
                .iter()
                .zip(t)
                .map(|(a, b)| f64::from(*a) * f64::from(*b))
                .sum::<f64>();
            if (nl - 1.0).abs() > 1e-4
                || (tl - 1.0).abs() > 1e-4
                || dot.abs() > 1e-4
                || t[3].abs() != 1.0
            {
                return Err(fail("typed法线/切线帧无效"));
            }
        }
        let material = mesh
            .material_index
            .map(|i| u32::try_from(i).map_err(source::io_error))
            .transpose()?;
        if !material_keys.contains_key(&material) {
            return Err(fail("mesh材质未携带"));
        }
        let m = material_keys[&material];
        if model.source_kind != ModelSourceKind::DynamicScene
            && m.volume.is_some()
            && mesh.volume_transform.is_none()
        {
            return Err(fail("volume来源未捕获厚度metric，需要重新Cook"));
        }
        if let Some(metric) = &mesh.volume_transform {
            metric.validate()?;
            bytes = checked_add(bytes, 72)?;
        }
        if mesh.vertices.uv1.is_empty()
            && m.texture_references()
                .any(|r| r.uv_transform.tex_coord == 1)
        {
            return Err(fail("实际UV1槽缺少第二UV数据"));
        }
        used_materials.insert(material);
        if (model.source_kind != ModelSourceKind::MeshLibrary) != mesh.source.node.is_some() {
            return Err(fail("node身份与源模式不一致"));
        }
        bytes = checked_add(
            bytes,
            (count as u64)
                .checked_mul(
                    (if mesh.vertices.uv1.is_empty() { 48 } else { 56 })
                        + if mesh.skin_binding.is_some() { 48 } else { 0 },
                )
                .and_then(|n| n.checked_add(mesh.indices.len() as u64 * 4))
                .ok_or_else(source::budget_error)?,
        )?;
    }
    bytes = checked_add(
        bytes,
        model
            .dynamic_scene
            .as_ref()
            .map(dynamic::wire::byte_len)
            .transpose()?
            .unwrap_or(0),
    )?;
    if material_keys
        .keys()
        .copied()
        .ne(used_materials.iter().copied())
        || names > limits.max_json_bytes
        || bytes > limits.max_output_bytes
    {
        return Err(fail("未使用材质或模型联合容量超额"));
    }
    Ok(())
}
pub(in crate::importers::model_importer) fn texture_bytes(
    texture: &crate::TexturePayload,
) -> XorResult<u64> {
    let mut bytes = if texture.mip_provenance.is_some() {
        18
    } else {
        13
    };
    // 参数化覆盖来源的wire携带真实cutoff/factor；模型bank目录必须计入同一8B。
    if let Some(parameters) = texture
        .mip_provenance
        .and_then(crate::TextureMipProvenance::wire_parameters)
    {
        bytes = checked_add(bytes, parameters.len() as u64)?;
    }
    for mip in &texture.mips {
        bytes = checked_add(bytes, checked_add(16, mip.rgba8.len() as u64)?)?;
    }
    if let Some(chain) = &texture.cooked_bc7 {
        bytes = checked_add(bytes, 100)?;
        for mip in &chain.mips {
            bytes = checked_add(bytes, checked_add(16, mip.blocks.len() as u64)?)?;
        }
    }
    if let Some(chain) = &texture.normal_statistics {
        // 复用唯一统计codec的长度；嵌套13只省独立XORMOM01的8B魔数。
        let tail = chain
            .encoded_byte_len()?
            .checked_sub(8)
            .ok_or_else(source::budget_error)?;
        bytes = checked_add(bytes, tail)?;
    }
    Ok(bytes)
}
