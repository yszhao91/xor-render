//! 长度、联合record、连续bank与摘要在大Vec/Arc解码前校验。
use super::*;
pub fn decode_model_payload(bytes: &[u8], limits: ModelImportLimits) -> XorResult<ModelData> {
    let read_plan::ModelReadPlan {
        metadata,
        data,
        dynamic,
    } = read_plan::plan(bytes, limits)?;
    let banks = data;
    let mut meshes = Vec::new();
    for mesh in metadata.meshes {
        let data = bytes_slice(data, mesh.bank)?;
        let mut vertices = VertexData {
            positions: reserved(mesh.vertices as usize)?,
            normals: reserved(mesh.vertices as usize)?,
            tangents: reserved(mesh.vertices as usize)?,
            uvs: reserved(mesh.vertices as usize)?,
            uv1: if mesh.has_uv1 {
                reserved(mesh.vertices as usize)?
            } else {
                Vec::new()
            },
        };
        let mut skin_rows = mesh
            .skin_binding
            .as_ref()
            .map(|_| reserved(mesh.vertices as usize))
            .transpose()?;
        let mut offset = 0;
        for _ in 0..mesh.vertices {
            vertices.positions.push(floats::<3>(data, &mut offset));
            vertices.normals.push(floats::<3>(data, &mut offset));
            vertices.tangents.push(floats::<4>(data, &mut offset));
            vertices.uvs.push(floats::<2>(data, &mut offset));
            if mesh.has_uv1 {
                vertices.uv1.push(floats::<2>(data, &mut offset));
            }
            if let Some(rows) = &mut skin_rows {
                rows.push(skin::row(data, &mut offset));
            }
        }
        let mut indices = reserved(mesh.indices as usize)?;
        for word in data[offset..].as_chunks::<4>().0 {
            indices.push(u32::from_le_bytes(*word));
        }
        let morph_targets = mesh
            .morph_targets
            .map(|span| {
                super::super::morph::decode_model_morph_targets(bytes_slice(banks, span)?, limits)
            })
            .transpose()?
            .unwrap_or_default();
        meshes.push(MeshData {
            morph_targets,
            skin_binding: mesh.skin_binding.map(|s| ModelSkinBinding {
                skin: s.skin,
                vertices: skin_rows.expect("pair rows"),
                joint_bounds: s
                    .joint_bounds
                    .into_iter()
                    .map(|b| {
                        b.map(|v| ModelJointBounds {
                            min: core::array::from_fn(|i| f32::from_bits(v[i])),
                            max: core::array::from_fn(|i| f32::from_bits(v[i + 3])),
                        })
                    })
                    .collect(),
            }),
            volume_transform: mesh
                .volume_transform
                .map(schema::glass::metric)
                .transpose()?,
            name: mesh.name,
            source: mesh.source,
            material_index: mesh.material_index.map(|i| i as usize),
            vertices,
            indices,
            tangent_diagnostics: mesh.tangent_diagnostics,
        });
    }
    let mut images = Vec::new();
    for image in metadata.images {
        let bank = bytes_slice(data, image.bank)?;
        // 版本、数值、作者配对、容量已全借用预检；此处才创建大型Arc。
        images.push(ModelImageAsset {
            image: image.image,
            recipe: image.recipe,
            texture: crate::TexturePayload::decode(bank)?,
        });
    }
    let model = ModelData {
        dynamic_scene: dynamic.map(|d| d.decode()).transpose()?,
        meshes,
        materials: metadata
            .materials
            .into_iter()
            .map(schema::Material::into_data)
            .collect(),
        images,
        source_kind: metadata.source_kind,
        selected_scene: metadata.selected_scene,
        source_material_count: metadata.source_material_count,
    };
    validate(&model, limits)?;
    Ok(model)
}
fn reserved<T>(count: usize) -> XorResult<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(count).map_err(source::io_error)?;
    Ok(v)
}
fn floats<const N: usize>(data: &[u8], offset: &mut usize) -> [f32; N] {
    std::array::from_fn(|_| {
        let value = f32::from_bits(u32::from_le_bytes(
            data[*offset..*offset + 4]
                .try_into()
                .expect("bank尺寸已检查"),
        ));
        *offset += 4;
        value
    })
}
