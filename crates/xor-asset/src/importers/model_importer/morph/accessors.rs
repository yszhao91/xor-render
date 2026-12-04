//! morph使用实际buffer（含sparse）参与同次proof；旧顶点sparse严门不放宽。
use super::*;
use std::collections::BTreeSet;
mod sparse;
pub(in crate::importers::model_importer) use sparse::validate_sparse;

pub(in crate::importers::model_importer) fn weights_for_node(
    node: &gltf::Node<'_>,
    json: &serde_json::Value,
) -> XorResult<Vec<f32>> {
    let Some(mesh) = node.mesh() else {
        if json["nodes"][node.index()].get("weights").is_some() {
            return Err(XorError::message("无mesh节点不能声明morph weights"));
        }
        return Ok(Vec::new());
    };
    let mut count = 0;
    for primitive in mesh.primitives() {
        let n = primitive.morph_targets().len();
        if n > 0 {
            if count != 0 && count != n {
                return Err(XorError::message("同mesh非空targets数量不同"));
            }
            count = n;
        }
    }
    if count > MODEL_MORPH_TARGET_LIMIT {
        return Err(XorError::message("morph首用域最多64目标"));
    }
    let raw = json["nodes"][node.index()]
        .get("weights")
        .or_else(|| json["meshes"][mesh.index()].get("weights"));
    if let Some(raw) = raw {
        let values = raw
            .as_array()
            .filter(|a| a.len() == count && count > 0)
            .ok_or_else(|| XorError::message("morph默认权重数量与targets不符"))?;
        values
            .iter()
            .map(|v| {
                v.as_f64()
                    .filter(|v| v.is_finite() && (*v as f32).is_finite())
                    .map(|v| v as f32)
                    .ok_or_else(|| XorError::message("morph权重非有限或不可表示"))
            })
            .collect()
    } else {
        Ok(vec![0.; count])
    }
}

pub(in crate::importers::model_importer) fn collect(
    primitive: &gltf::Primitive<'_>,
    raw: &serde_json::Value,
    buffers: &mut BTreeSet<usize>,
) -> XorResult<()> {
    let count = primitive
        .get(&gltf::Semantic::Positions)
        .expect("POSITION已校验")
        .count();
    if primitive.morph_targets().len() > MODEL_MORPH_TARGET_LIMIT {
        return Err(XorError::message("morph首用域最多64目标"));
    }
    for (target, raw) in primitive
        .morph_targets()
        .zip(raw["targets"].as_array().into_iter().flatten())
    {
        let object = raw
            .as_object()
            .ok_or_else(|| XorError::message("morph target不是属性表"))?;
        if object.is_empty()
            || object
                .keys()
                .any(|key| !matches!(key.as_str(), "POSITION" | "NORMAL" | "TANGENT"))
        {
            return Err(XorError::message(
                "morph首用域仅POSITION/NORMAL/TANGENT，不能丢其它属性",
            ));
        }
        for (semantic, accessor) in [
            (gltf::Semantic::Positions, target.positions()),
            (gltf::Semantic::Normals, target.normals()),
            (gltf::Semantic::Tangents, target.tangents()),
        ] {
            if let Some(accessor) = accessor {
                if primitive.get(&semantic).is_none()
                    || accessor.count() != count
                    || accessor.data_type() != gltf::accessor::DataType::F32
                    || accessor.dimensions() != gltf::accessor::Dimensions::Vec3
                    || accessor.normalized()
                {
                    return Err(XorError::message(
                        "morph属性必须有基础属性、同数量FLOAT VEC3",
                    ));
                }
                if semantic == gltf::Semantic::Positions
                    && (accessor.min().is_none() || accessor.max().is_none())
                {
                    return Err(XorError::message("morph POSITION缺min/max"));
                }
                collect_accessor(&accessor, buffers)?;
            }
        }
    }
    Ok(())
}

pub(in crate::importers::model_importer) fn collect_accessor(
    accessor: &gltf::Accessor<'_>,
    buffers: &mut BTreeSet<usize>,
) -> XorResult<()> {
    if let Some(view) = accessor.view() {
        range(
            &view,
            accessor.offset(),
            accessor.count(),
            accessor.size(),
            view.stride().unwrap_or(accessor.size()),
        )?;
        buffers.insert(view.buffer().index());
    } else if accessor.sparse().is_none() {
        return Err(XorError::message("morph accessor无base或sparse"));
    }
    if let Some(sparse) = accessor.sparse() {
        if sparse.count() == 0 || sparse.count() > accessor.count() {
            return Err(XorError::message("morph sparse数量无效"));
        }
        let indices = sparse.indices();
        let index_size = match indices.index_type() {
            gltf::accessor::sparse::IndexType::U8 => 1,
            gltf::accessor::sparse::IndexType::U16 => 2,
            gltf::accessor::sparse::IndexType::U32 => 4,
        };
        range(
            &indices.view(),
            indices.offset(),
            sparse.count(),
            index_size,
            index_size,
        )?;
        let values = sparse.values();
        range(
            &values.view(),
            values.offset(),
            sparse.count(),
            accessor.size(),
            accessor.size(),
        )?;
        buffers.insert(indices.view().buffer().index());
        buffers.insert(values.view().buffer().index());
    }
    Ok(())
}

fn range(
    view: &gltf::buffer::View<'_>,
    offset: usize,
    count: usize,
    size: usize,
    stride: usize,
) -> XorResult<()> {
    let end = count
        .checked_sub(1)
        .and_then(|n| n.checked_mul(stride))
        .and_then(|n| n.checked_add(offset))
        .and_then(|n| n.checked_add(size));
    let view_end = view.offset().checked_add(view.length());
    if stride < size
        || end.is_none_or(|n| n > view.length())
        || view_end.is_none_or(|n| n > view.buffer().length())
    {
        return Err(XorError::message("morph accessor实际范围越界"));
    }
    Ok(())
}

pub(in crate::importers::model_importer) fn preflight(
    primitive: &gltf::Primitive<'_>,
    limits: ModelImportLimits,
    used: &mut u64,
) -> XorResult<()> {
    let count = primitive.morph_targets().len() as u64;
    if count == 0 {
        return Ok(());
    }
    let vertices = primitive
        .get(&gltf::Semantic::Positions)
        .expect("POSITION已校验")
        .count() as u64;
    let indices = primitive.indices().map_or(vertices, |a| a.count() as u64);
    let corners = if primitive.mode() == gltf::mesh::Mode::Triangles {
        indices
    } else {
        indices
            .saturating_sub(2)
            .checked_mul(3)
            .ok_or_else(source::budget_error)?
    };
    // 所有最终36B差值、源通道、单target几何/Mikk副本与保序corner同时存活。
    let bytes = corners
        .checked_mul(count)
        .and_then(|n| n.checked_mul(36))
        .and_then(|n| {
            vertices
                .checked_mul(count)
                .and_then(|v| v.checked_mul(36))
                .and_then(|v| n.checked_add(v))
        })
        .and_then(|n| corners.checked_mul(640).and_then(|v| n.checked_add(v)))
        .and_then(|n| n.checked_add(count * std::mem::size_of::<ModelMorphTarget>() as u64 * 2))
        .ok_or_else(source::budget_error)?;
    *used = used.checked_add(bytes).ok_or_else(source::budget_error)?;
    if *used > limits.max_working_bytes || bytes > limits.max_output_bytes {
        return Err(source::budget_error());
    }
    Ok(())
}

pub(in crate::importers::model_importer) fn read_targets(
    primitive: &gltf::Primitive<'_>,
    buffers: &[gltf::buffer::Data],
) -> XorResult<Vec<ModelMorphTarget>> {
    for target in primitive.morph_targets() {
        for a in [target.positions(), target.normals(), target.tangents()]
            .into_iter()
            .flatten()
        {
            validate_sparse(&a, buffers)?;
        }
    }
    let reader = primitive.reader(|b| buffers.get(b.index()).map(|d| d.0.as_slice()));
    let targets = reader
        .read_morph_targets()
        .map(|(p, n, t)| ModelMorphTarget {
            positions: p.map_or_else(Vec::new, Iterator::collect),
            normals: n.map_or_else(Vec::new, Iterator::collect),
            tangents: t.map_or_else(Vec::new, Iterator::collect),
        })
        .collect::<Vec<_>>();
    for (target, data) in primitive.morph_targets().zip(&targets) {
        if let Some(accessor) = target.positions() {
            for (declared, lower) in [(accessor.min(), true), (accessor.max(), false)] {
                let declared = declared
                    .and_then(|v| v.as_array().cloned())
                    .filter(|v| v.len() == 3)
                    .ok_or_else(|| XorError::message("morph POSITION min/max不是VEC3"))?;
                for (axis, value) in declared.iter().enumerate() {
                    let actual = data.positions.iter().map(|v| v[axis]).fold(
                        if lower {
                            f32::INFINITY
                        } else {
                            f32::NEG_INFINITY
                        },
                        if lower { f32::min } else { f32::max },
                    );
                    if value.as_f64().is_none_or(|v| {
                        !v.is_finite() || !(v as f32).is_finite() || v as f32 != actual
                    }) {
                        return Err(XorError::message("morph POSITION min/max与实际差值不符"));
                    }
                }
            }
        }
    }
    validate_model_morph_targets(
        &targets,
        primitive
            .get(&gltf::Semantic::Positions)
            .expect("已校验")
            .count(),
    )?;
    Ok(targets)
}
