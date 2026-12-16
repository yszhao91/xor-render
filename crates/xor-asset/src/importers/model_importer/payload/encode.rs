//! 整批计划后一次写入；涂层选择v6，旧模型仍保持原2..5字节。
use super::*;
use schema::{Image, Material, Mesh, Metadata, Span};
pub fn encode_model_payload(model: &ModelData, limits: ModelImportLimits) -> XorResult<Vec<u8>> {
    validate(model, limits)?;
    let mut cursor = 0u64;
    let mut meshes = Vec::new();
    let mut images = Vec::new();
    let mut largest_texture = 0u64;
    for mesh in &model.meshes {
        let bytes = (mesh.vertices.positions.len() as u64)
            .checked_mul(
                (if mesh.vertices.uv1.is_empty() { 48 } else { 56 })
                    + if mesh.skin_binding.is_some() { 48 } else { 0 },
            )
            .and_then(|n| n.checked_add(mesh.indices.len() as u64 * 4))
            .ok_or_else(source::budget_error)?;
        let bank = Span {
            offset: cursor,
            bytes,
        };
        cursor = checked_add(cursor, bytes)?;
        let morph_targets = if mesh.morph_targets.is_empty() {
            None
        } else {
            let bytes = super::super::morph::encoded_model_morph_targets_byte_len(
                &mesh.morph_targets,
                mesh.vertices.positions.len(),
                limits,
            )?;
            let span = Span {
                offset: cursor,
                bytes,
            };
            cursor = checked_add(cursor, bytes)?;
            Some(span)
        };
        meshes.push(Mesh {
            morph_targets,
            skin_binding: mesh.skin_binding.as_ref().map(|s| schema::SkinBinding {
                skin: s.skin,
                joint_bounds: s
                    .joint_bounds
                    .iter()
                    .map(|b| {
                        b.map(|b| {
                            core::array::from_fn(|i| {
                                if i < 3 {
                                    b.min[i].to_bits()
                                } else {
                                    b.max[i - 3].to_bits()
                                }
                            })
                        })
                    })
                    .collect(),
            }),
            volume_transform: mesh
                .volume_transform
                .map(|m| std::array::from_fn(|i| m.baked_from_mesh[i / 3][i % 3].to_bits())),
            name: mesh.name.clone(),
            source: mesh.source,
            material_index: mesh.material_index.map(|i| i as u32),
            vertices: mesh.vertices.positions.len() as u32,
            indices: u32::try_from(mesh.indices.len()).map_err(source::io_error)?,
            bank,
            tangent_diagnostics: mesh.tangent_diagnostics,
            has_uv1: !mesh.vertices.uv1.is_empty(),
        });
    }
    let dynamic_scene = model
        .dynamic_scene
        .as_ref()
        .map(|d| {
            let bytes = dynamic::wire::byte_len(d)?;
            let span = Span {
                offset: cursor,
                bytes,
            };
            cursor = checked_add(cursor, bytes)?;
            Ok::<_, XorError>(span)
        })
        .transpose()?;
    for image in &model.images {
        let bytes = texture_bytes(&image.texture)?;
        largest_texture = largest_texture.max(bytes);
        let bank = Span {
            offset: cursor,
            bytes,
        };
        cursor = checked_add(cursor, bytes)?;
        images.push(Image {
            image: image.image,
            recipe: image.recipe,
            bank,
        });
    }
    let metadata = Metadata {
        dynamic_scene,
        source_kind: model.source_kind,
        selected_scene: model.selected_scene,
        source_material_count: model.source_material_count,
        meshes,
        materials: model.materials.iter().map(Material::from_data).collect(),
        images,
    };
    let json = serde_json::to_vec(&metadata).map_err(source::io_error)?;
    if json.len() as u64 > limits.max_json_bytes {
        return Err(fail("metadata超过JSON限额"));
    }
    let total = checked_add(HEADER as u64, checked_add(json.len() as u64, cursor)?)?;
    // typed作者、完整输出与当前临时XORTEX wire同活；不先分配大输出再查额度。
    let metric_bytes = model
        .meshes
        .iter()
        .filter(|m| m.volume_transform.is_some())
        .count() as u64
        * 72;
    let dynamic_bytes = model
        .dynamic_scene
        .as_ref()
        .map(|d| {
            Ok::<_, XorError>(
                dynamic::working_bytes(d)?.max(dynamic::wire::preflight_capacity(
                    dynamic::wire::byte_len(d)?,
                    d.nodes.len() as u64,
                    d.skins.len() as u64,
                )?),
            )
        })
        .transpose()?
        .unwrap_or(0);
    let morph_headers = morph::headers(model)?;
    let bounds_bytes = model
        .meshes
        .iter()
        .filter_map(|m| m.skin_binding.as_ref())
        .map(|s| {
            s.joint_bounds.len() as u64 * std::mem::size_of::<Option<ModelJointBounds>>() as u64
        })
        .sum::<u64>();
    if total > limits.max_output_bytes
        || checked_add(
            checked_add(
                checked_add(metric_bytes, morph_headers)?,
                checked_add(
                    dynamic_bytes,
                    bounds_bytes
                        .checked_mul(2)
                        .ok_or_else(source::budget_error)?,
                )?,
            )?,
            checked_add(cursor, checked_add(total, largest_texture)?)?,
        )? > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    let mut output = Vec::new();
    output
        .try_reserve_exact(usize::try_from(total).map_err(source::io_error)?)
        .map_err(source::io_error)?;
    output.extend_from_slice(MAGIC);
    // 实际统计才选v5；无统计的默认/sampler/双UV仍分别保留原v2/v3/v4字节。
    let references = || {
        model
            .materials
            .iter()
            .flat_map(MaterialData::texture_references)
    };
    let version = if model
        .materials
        .iter()
        .any(|m| m.emissive_strength.is_some())
    {
        14u16
    } else if references().any(|r| {
        matches!(
            r.recipe,
            crate::TextureMipRecipe::Color {
                alpha: crate::TextureAlphaFilter::MaskAreaProbability { .. }
            }
        )
    }) {
        13u16
    } else if references().any(|r| material::is_coverage(r.recipe)) {
        12u16
    } else if model.meshes.iter().any(|m| !m.morph_targets.is_empty())
        || model
            .dynamic_scene
            .as_ref()
            .is_some_and(dynamic::wire::has_morph)
    {
        11u16
    } else if model
        .materials
        .iter()
        .any(|m| m.anisotropy.is_some() || m.sheen.is_some())
    {
        10u16
    } else if model.dynamic_scene.is_some() {
        9u16
    } else if model
        .materials
        .iter()
        .any(|m| m.transmission.is_some() || m.volume.is_some())
        || model.meshes.iter().any(|m| m.volume_transform.is_some())
    {
        8u16
    } else if model
        .materials
        .iter()
        .any(|m| m.ior.is_some() || m.specular.is_some())
    {
        7u16
    } else if model.materials.iter().any(|m| m.clearcoat.is_some()) {
        6u16
    } else if model
        .images
        .iter()
        .any(|i| i.texture.normal_statistics.is_some())
    {
        5u16
    } else if model.meshes.iter().any(|m| !m.vertices.uv1.is_empty())
        || references().any(|r| !r.uv_transform.is_default())
    {
        4u16
    } else if references().any(|r| !r.sampler.is_default()) {
        3u16
    } else {
        2u16
    };
    output.extend_from_slice(&version.to_le_bytes());
    output.extend_from_slice(&(json.len() as u64).to_le_bytes());
    output.extend_from_slice(&cursor.to_le_bytes());
    output.extend_from_slice(&[0; 32]);
    output.extend_from_slice(&json);
    banks::append(&model.meshes, &mut output)?;
    if let Some(scene) = &model.dynamic_scene {
        dynamic::wire::append(scene, &mut output)?;
    }
    for image in &model.images {
        output.extend_from_slice(&image.texture.encode()?);
    }
    let digest = Sha256::digest(&output[HEADER..]);
    output[26..58].copy_from_slice(&digest);
    if output.len() as u64 != total {
        return Err(fail("实际写入长度与准入不符"));
    }
    Ok(output)
}
