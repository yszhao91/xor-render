//! glTF三角拓扑与顶点输入读取；不再用常量伪造缺失法线/切线。
use super::*;

pub(super) fn mesh_data(
    name: &str,
    primitive: gltf::Primitive<'_>,
    buffers: &[gltf::buffer::Data],
    settings: &ModelImportSettings,
    material: &MaterialData,
) -> XorResult<MeshData> {
    mesh_data_skinned(name, primitive, buffers, settings, material, None)
}

pub(super) fn mesh_data_skinned(
    name: &str,
    primitive: gltf::Primitive<'_>,
    buffers: &[gltf::buffer::Data],
    settings: &ModelImportSettings,
    material: &MaterialData,
    skin: Option<(u32, usize)>,
) -> XorResult<MeshData> {
    let reader =
        primitive.reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()));
    let positions = reader
        .read_positions()
        .ok_or_else(|| XorError::message("模型缺少POSITION，当前不支持扩展生成位置"))?
        .map(|position| position.map(|value| value * settings.scale))
        .collect::<Vec<_>>();
    if positions.len() > u32::MAX as usize {
        return Err(XorError::message("模型位置数量超过u32索引范围"));
    }
    let source_indices = reader
        .read_indices()
        .map(|values| values.into_u32().collect())
        .unwrap_or_else(|| (0..positions.len() as u32).collect());
    let mut indices = triangles(source_indices, primitive.mode())?;
    // 导入级负统一缩放改变手性：同时调整绕序与显式法线/切线，保持正面语义。
    let sign = settings.scale.signum();
    if sign < 0.0 {
        for face in indices.as_chunks_mut::<3>().0 {
            face.swap(1, 2);
        }
    }
    let normals = reader
        .read_normals()
        .map(|values| values.map(|normal| normal.map(|v| v * sign)).collect());
    let tangents = reader
        .read_tangents()
        .map(|values| values.map(|tangent| tangent.map(|v| v * sign)).collect());
    let uvs = reader
        .read_tex_coords(0)
        .map(|values| values.into_f32().collect());
    let uses_uv1 = primitive.get(&gltf::Semantic::TexCoords(1)).is_some();
    let uv1 = if uses_uv1 {
        reader
            .read_tex_coords(1)
            .map(|values| values.into_f32().collect())
    } else {
        None
    };
    let normal_set = material
        .tangent_texture_reference()
        .map_or(0, |r| r.uv_transform.tex_coord);
    let skin_rows = skin
        .map(|(_, count)| dynamic::vertices(&primitive, buffers, count))
        .transpose()?;
    let (completed, morph_targets) = if primitive.morph_targets().len() != 0 {
        let targets = morph::read_targets(&primitive, buffers)?;
        let (v, i, d, s, targets) = morph::complete(
            morph::Input {
                positions,
                normals,
                tangents,
                uvs: geometry::GeometryUvs {
                    uv0: uvs,
                    uv1,
                    normal_set,
                },
                indices,
                skin: skin_rows,
            },
            targets,
            settings,
            material.tangent_texture_reference().is_some(),
        )?;
        (Ok((v, i, d, s)), targets)
    } else {
        (
            if skin_rows.is_some() {
                super::geometry::complete_skinned_uvs(
                    positions,
                    normals,
                    tangents,
                    super::geometry::GeometryUvs {
                        uv0: uvs,
                        uv1,
                        normal_set,
                    },
                    indices,
                    settings.generate_tangents,
                    material.tangent_texture_reference().is_some(),
                    settings.tangent_policy,
                    skin_rows,
                )
            } else {
                super::geometry::complete_uvs(
                    positions,
                    normals,
                    tangents,
                    super::geometry::GeometryUvs {
                        uv0: uvs,
                        uv1,
                        normal_set,
                    },
                    indices,
                    settings.generate_tangents,
                    material.tangent_texture_reference().is_some(),
                    settings.tangent_policy,
                )
                .map(|(v, i, d)| (v, i, d, None))
            },
            Vec::new(),
        )
    };
    let (vertices, indices, tangent_diagnostics, skin_rows) =
        completed.map_err(|error| XorError::message(format!("模型基元 {name}：{error}")))?;
    Ok(MeshData {
        morph_targets,
        volume_transform: None,
        skin_binding: skin
            .zip(skin_rows)
            .map(|((index, count), rows)| dynamic::binding(index, rows, &vertices.positions, count))
            .transpose()?,
        name: name.to_string(),
        vertices,
        indices,
        material_index: primitive.material().index(),
        tangent_diagnostics,
        source: ModelPrimitiveSource {
            node: None,
            mesh: 0,
            primitive: primitive.index() as u32,
        },
    })
}

/// reader/几何完成前保守计算最坏角点展开、Mikk输入输出与索引工作容量。
pub(super) fn preflight(
    primitive: &gltf::Primitive<'_>,
    limits: ModelImportLimits,
    used: &mut u64,
    tangent_policy: ModelTangentPolicy,
    uses_uv1: bool,
) -> XorResult<()> {
    let vertices = primitive
        .get(&gltf::Semantic::Positions)
        .ok_or_else(|| XorError::message("模型缺少POSITION"))?
        .count() as u64;
    let indices = primitive.indices().map_or(vertices, |a| a.count() as u64);
    let triangles = match primitive.mode() {
        gltf::mesh::Mode::Triangles => indices,
        gltf::mesh::Mode::TriangleStrip | gltf::mesh::Mode::TriangleFan => indices
            .saturating_sub(2)
            .checked_mul(3)
            .ok_or_else(source::budget_error)?,
        _ => return Err(XorError::message("StaticUv0只接受三角拓扑")),
    };
    // 源顶点、最坏角点、哈希/Mikk scratch保守按每角点256B；不是allocator RSS证明。
    // 补全目录只按缺角建；最坏每角额外64B已在任何分配前联合准入。
    let corner_bytes = if tangent_policy != ModelTangentPolicy::Strict {
        320
    } else {
        256
    };
    let stride = if uses_uv1 { 56 } else { 48 };
    let bytes = vertices
        .checked_mul(stride)
        .and_then(|n| {
            triangles
                .checked_mul(corner_bytes + if uses_uv1 { 24 } else { 0 })
                .and_then(|t| n.checked_add(t))
        })
        .ok_or_else(source::budget_error)?;
    *used = used.checked_add(bytes).ok_or_else(source::budget_error)?;
    if *used > limits.max_working_bytes
        || triangles
            .checked_mul(stride + 4)
            .ok_or_else(source::budget_error)?
            > limits.max_output_bytes
        || triangles > u32::MAX.into()
    {
        return Err(source::budget_error());
    }
    Ok(())
}

/// 按glTF定义转换三角条带/扇，其他几何不能静默送入TriangleList。
fn triangles(indices: Vec<u32>, mode: gltf::mesh::Mode) -> XorResult<Vec<u32>> {
    use gltf::mesh::Mode;
    match mode {
        Mode::Triangles if !indices.is_empty() && indices.len().is_multiple_of(3) => Ok(indices),
        Mode::TriangleStrip | Mode::TriangleFan if indices.len() >= 3 => {
            let mut triangles = Vec::with_capacity((indices.len() - 2) * 3);
            for offset in 0..indices.len() - 2 {
                let triangle = if mode == Mode::TriangleFan {
                    [indices[0], indices[offset + 1], indices[offset + 2]]
                } else if offset % 2 == 0 {
                    [indices[offset], indices[offset + 1], indices[offset + 2]]
                } else {
                    [indices[offset + 1], indices[offset], indices[offset + 2]]
                };
                triangles.extend(triangle);
            }
            Ok(triangles)
        }
        _ => Err(XorError::message(
            "当前模型渲染只支持有效三角列表、条带或扇拓扑",
        )),
    }
}
