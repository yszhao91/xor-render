//! 原完成算法纯搬移；morph只增加保序corner出口，不改变默认重索引。
use super::*;
#[allow(clippy::too_many_arguments)]
pub(super) fn complete(
    positions: Vec<[f32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    tangents: Option<Vec<[f32; 4]>>,
    uvs: GeometryUvs,
    indices: Vec<u32>,
    generate_tangents: bool,
    needs_normal_map: bool,
    tangent_policy: ModelTangentPolicy,
    mut skin: Option<Vec<ModelSkinVertex>>,
    preserve_corners: bool,
) -> XorResult<CompletedGeometry> {
    let mut diagnostics = ModelTangentDiagnostics {
        policy: tangent_policy,
        ..Default::default()
    };
    let GeometryUvs {
        uv0: uvs,
        uv1,
        normal_set,
    } = uvs;
    let count = positions.len();
    if skin.as_ref().is_some_and(|v| v.len() != count) {
        return Err(XorError::message("skin原行与位置未配对"));
    }
    if count == 0
        || count > u32::MAX as usize
        || indices.iter().any(|&index| index as usize >= count)
        || positions.iter().flatten().any(|v| !v.is_finite())
    {
        return Err(XorError::message("位置非有限、为空或索引越界"));
    }
    if normals.as_ref().is_some_and(|values| values.len() != count)
        || uvs.as_ref().is_some_and(|values| {
            values.len() != count || values.iter().flatten().any(|v| !v.is_finite())
        })
    {
        return Err(XorError::message("法线/UV数量与位置不符或包含非有限数据"));
    }
    if normal_set > 1
        || uv1.as_ref().is_some_and(|values| {
            values.len() != count || values.iter().flatten().any(|v| !v.is_finite())
        })
    {
        return Err(XorError::message("UV1数量/有限值或normal UV编号无效"));
    }
    let has_uvs = if normal_set == 1 {
        uv1.is_some()
    } else {
        uvs.is_some()
    };
    if needs_normal_map && !has_uvs {
        return Err(XorError::message(
            "normal texture缺少对应UV，不能生成有效切线空间",
        ));
    }
    let mut vertices = VertexData {
        positions,
        normals: Vec::new(),
        tangents: Vec::new(),
        uvs: uvs.unwrap_or_else(|| vec![[0.0; 2]; count]),
        uv1: uv1.unwrap_or_default(),
    };
    let (indices, provided_tangents) = if let Some(normals) = normals {
        vertices.normals = normals
            .into_iter()
            .map(normalize)
            .collect::<XorResult<_>>()?;
        (indices, tangents)
    } else {
        // glTF缺NORMAL是flat，不是smooth；此时原TANGENT必须忽略。
        let mut flat = VertexData {
            positions: Vec::with_capacity(indices.len()),
            normals: Vec::with_capacity(indices.len()),
            uvs: Vec::with_capacity(indices.len()),
            tangents: Vec::new(),
            uv1: if vertices.uv1.is_empty() {
                Vec::new()
            } else {
                Vec::with_capacity(indices.len())
            },
        };
        for face in indices.as_chunks::<3>().0 {
            let normal = face_normal(
                vertices.positions[face[0] as usize],
                vertices.positions[face[1] as usize],
                vertices.positions[face[2] as usize],
            )?;
            for &index in face {
                flat.positions.push(vertices.positions[index as usize]);
                flat.normals.push(normal);
                flat.uvs.push(vertices.uvs[index as usize]);
                if !vertices.uv1.is_empty() {
                    flat.uv1.push(vertices.uv1[index as usize]);
                }
            }
        }
        if let Some(rows) = skin.take() {
            skin = Some(indices.iter().map(|&i| rows[i as usize]).collect());
        }
        vertices = flat;
        if indices.len() > u32::MAX as usize {
            return Err(XorError::message("面角数量超过u32索引范围"));
        }
        ((0..indices.len() as u32).collect(), None)
    };
    // 交换Vec owner让原Mikk/精确退化目录读取实际normal UV，不复制全场数组。
    if normal_set == 1 {
        std::mem::swap(&mut vertices.uvs, &mut vertices.uv1);
    }
    let corner_tangents = if let Some(tangents) = provided_tangents {
        if tangents.len() != vertices.positions.len()
            || tangents
                .iter()
                .any(|t| t.iter().any(|v| !v.is_finite()) || t[3].abs() != 1.0)
        {
            return Err(XorError::message("显式TANGENT数量、有限值或手性无效"));
        }
        for face in indices.as_chunks::<3>().0 {
            if face
                .iter()
                .any(|&index| tangents[index as usize][3] != tangents[face[0] as usize][3])
            {
                return Err(XorError::message("同一三角形的TANGENT手性不一致"));
            }
        }
        indices
            .iter()
            .map(|&index| {
                let t = tangents[index as usize];
                let xyz = normalize([t[0], t[1], t[2]])?;
                let normal = vertices.normals[index as usize];
                if normal
                    .iter()
                    .zip(xyz)
                    .map(|(n, t)| n * t)
                    .sum::<f32>()
                    .abs()
                    > 0.001
                {
                    return Err(XorError::message(
                        "显式TANGENT与法线不正交，不能构造有效切线空间",
                    ));
                }
                Ok([xyz[0], xyz[1], xyz[2], t[3]])
            })
            .collect::<XorResult<Vec<_>>>()?
    } else if has_uvs && generate_tangents {
        let generated = super::super::tangents::generate(&vertices, &indices);
        if needs_normal_map {
            let (tangents, report) =
                super::super::tangents::complete(&vertices, &indices, generated, tangent_policy)?;
            diagnostics = report;
            tangents
        } else {
            super::untextured::complete(&vertices, &indices, generated)?
        }
    } else {
        if needs_normal_map {
            return Err(XorError::message(
                "已关闭切线生成且normal texture缺少显式切线",
            ));
        }
        indices
            .iter()
            .map(|&index| untextured_tangent(vertices.normals[index as usize]))
            .collect()
    };
    if normal_set == 1 {
        std::mem::swap(&mut vertices.uvs, &mut vertices.uv1);
    }
    let (vertices, indices, skin) = if preserve_corners {
        if indices.len() != vertices.positions.len()
            || indices.iter().enumerate().any(|(i, v)| i != *v as usize)
        {
            return Err(XorError::message("morph完成必须保序corner目录"));
        }
        vertices.tangents = corner_tangents;
        (vertices, indices, skin)
    } else {
        reindex::complete(&vertices, &indices, &corner_tangents, skin.as_deref())?
    };
    Ok((vertices, indices, diagnostics, skin))
}
