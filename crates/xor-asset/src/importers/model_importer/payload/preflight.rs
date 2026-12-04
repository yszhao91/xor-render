//! 大几何/Arc之前校验metadata闭包、图片用途以及借用的法线/切线帧。
use super::*;
use std::collections::{BTreeMap, BTreeSet};
pub(super) fn check(
    metadata: &schema::Metadata,
    data: &[u8],
    limits: ModelImportLimits,
) -> XorResult<()> {
    if metadata.source_material_count > limits.max_records
        || (metadata.source_kind != ModelSourceKind::MeshLibrary)
            != metadata.selected_scene.is_some()
    {
        return Err(fail("source模式或原材质计数无效"));
    }
    let names = metadata
        .materials
        .iter()
        .map(|m| m.name.len() as u64)
        .chain(metadata.meshes.iter().map(|m| m.name.len() as u64))
        .try_fold(0u64, checked_add)?;
    if names > limits.max_json_bytes {
        return Err(source::budget_error());
    }
    let mut materials = BTreeMap::new();
    let mut required = BTreeSet::new();
    for m in &metadata.materials {
        if materials.insert(m.source_index, m).is_some()
            || m.source_index
                .is_some_and(|i| i >= metadata.source_material_count)
        {
            return Err(fail("材质source索引重复/越界"));
        }
        if let Some(v) = &m.volume {
            v.distance.value()?;
        }
        material::validate(&m.clone().into_data())?;
        let f = m.factors.map(f32::from_bits);
        if !f.iter().all(|v| v.is_finite())
            || f[..9].iter().any(|v| !(0.0..=1.0).contains(v))
            || f[9] < 0.0
            || !(0.0..=1.0).contains(&f[11])
        {
            return Err(fail("材质floatbits不符合Surface合同"));
        }
        if let Some(coat) = &m.clearcoat {
            coat.validate()?;
        }
        for r in m.texture_references() {
            r.validate()?;
            required.insert((r.image, r.recipe.metadata_value().expect("已验证")));
        }
    }
    let mut used = BTreeSet::new();
    for mesh in &metadata.meshes {
        if !materials.contains_key(&mesh.material_index)
            || (metadata.source_kind != ModelSourceKind::MeshLibrary) != mesh.source.node.is_some()
        {
            return Err(fail("mesh来源/材质身份无效"));
        }
        used.insert(mesh.material_index);
        let material = materials[&mesh.material_index];
        if metadata.source_kind != ModelSourceKind::DynamicScene
            && material.volume.is_some()
            && mesh.volume_transform.is_none()
        {
            return Err(fail("volume来源未捕获厚度metric，需要重新Cook"));
        }
        if let Some(bits) = mesh.volume_transform {
            schema::glass::metric(bits)?;
        }
        if !mesh.has_uv1
            && material
                .texture_references()
                .any(|r| r.uv_transform.tex_coord == 1)
        {
            return Err(fail("实际UV1槽缺少第二UV bank"));
        }
        let stride =
            (if mesh.has_uv1 { 56 } else { 48 }) + if mesh.skin_binding.is_some() { 48 } else { 0 };
        let bank = bytes_slice(data, mesh.bank)?;
        for row in bank[..mesh.vertices as usize * stride].chunks(stride) {
            frame(row)?;
        }
        for triangle in bank[mesh.vertices as usize * stride..].as_chunks::<12>().0 {
            let sign = |offset: usize| {
                let index =
                    u32::from_le_bytes(triangle[offset..offset + 4].try_into().expect("完整索引"))
                        as usize;
                value(&bank[index * stride..index * stride + stride], 36)
            };
            if sign(0) != sign(4) || sign(0) != sign(8) {
                return Err(fail("同三角形TANGENT手性不一致"));
            }
        }
    }
    if materials.keys().copied().ne(used.iter().copied()) {
        return Err(fail("metadata带未使用材质"));
    }
    let mut actual = BTreeSet::new();
    for image in &metadata.images {
        let reference = ModelTextureReference {
            image: image.image,
            recipe: image.recipe,
            sampler: Default::default(),
            uv_transform: Default::default(),
        };
        reference.validate()?;
        if !actual.insert((image.image, image.recipe.metadata_value().expect("已验证"))) {
            return Err(fail("图片角色重复"));
        }
        let bank = bytes_slice(data, image.bank)?;
        // 参数化来源由唯一借用codec解析；不在模型侧猜固定tag偏移或分配大Arc。
        let p = crate::TexturePayload::encoded_mip_provenance(bank)?
            .ok_or_else(|| fail("模型图片缺已完成配方来源"))?;
        if p.recipe() != image.recipe
            || (bank[8] == 1) != matches!(image.recipe, crate::TextureMipRecipe::Color { .. })
        {
            return Err(fail("图片来源/sRGB与角色不一致"));
        }
    }
    if actual != required {
        return Err(fail("metadata图片与实际材质闭包不一致"));
    }
    Ok(())
}
fn frame(row: &[u8]) -> XorResult<()> {
    let n = [value(row, 12), value(row, 16), value(row, 20)];
    let t = [value(row, 24), value(row, 28), value(row, 32)];
    let square = |v: [f32; 3]| v.map(f64::from).iter().map(|f| f * f).sum::<f64>();
    let dot = n
        .iter()
        .zip(t)
        .map(|(a, b)| f64::from(*a) * f64::from(b))
        .sum::<f64>();
    if (square(n) - 1.0).abs() > 1e-4
        || (square(t) - 1.0).abs() > 1e-4
        || dot.abs() > 1e-4
        || value(row, 36).abs() != 1.0
    {
        return Err(fail("几何bank方向帧无效"));
    }
    Ok(())
}
fn value(row: &[u8], offset: usize) -> f32 {
    f32::from_bits(u32::from_le_bytes(
        row[offset..offset + 4].try_into().expect("完整typed顶点"),
    ))
}
