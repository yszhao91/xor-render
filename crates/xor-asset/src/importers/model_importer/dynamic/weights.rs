//! 原8影响与最终角点顶点严格配对；所有索引包括零权重均须合法。
use super::*;
pub(in crate::importers::model_importer) fn vertices(
    primitive: &gltf::Primitive<'_>,
    buffers: &[gltf::buffer::Data],
    joint_count: usize,
) -> XorResult<Vec<ModelSkinVertex>> {
    let reader = primitive.reader(|b| buffers.get(b.index()).map(|d| d.0.as_slice()));
    let count = primitive
        .get(&gltf::Semantic::Positions)
        .ok_or_else(|| XorError::message("缺POSITION"))?
        .count();
    let mut output = vec![
        ModelSkinVertex {
            joints: [0; 8],
            weights: [0.; 8]
        };
        count
    ];
    let mut integer_sum = vec![0u32; count];
    let mut all_integer = true;
    for set in 0..2 {
        let j = reader.read_joints(set);
        let w = reader.read_weights(set);
        if set == 0 && (j.is_none() || w.is_none()) || j.is_some() != w.is_some() {
            return Err(XorError::message("skin必须成对JOINTS/WEIGHTS0及可选1"));
        }
        let Some(j) = j else { continue };
        let w = w.expect("已验证pair");
        let js = j.into_u16().collect::<Vec<_>>();
        use gltf::mesh::util::ReadWeights;
        let ws = match w {
            ReadWeights::U8(v) => v
                .enumerate()
                .map(|(i, w)| {
                    integer_sum[i] += w.iter().map(|v| u32::from(*v) * 257).sum::<u32>();
                    w.map(|v| f32::from(v) / 255.)
                })
                .collect::<Vec<_>>(),
            ReadWeights::U16(v) => v
                .enumerate()
                .map(|(i, w)| {
                    integer_sum[i] += w.iter().map(|v| u32::from(*v)).sum::<u32>();
                    w.map(|v| f32::from(v) / 65535.)
                })
                .collect::<Vec<_>>(),
            ReadWeights::F32(v) => {
                all_integer = false;
                v.collect::<Vec<_>>()
            }
        };
        if js.len() != count || ws.len() != count {
            return Err(XorError::message("skin行数量不符"));
        }
        for ((dst, j), w) in output.iter_mut().zip(js).zip(ws) {
            let start = set as usize * 4;
            dst.joints[start..start + 4].copy_from_slice(&j);
            dst.weights[start..start + 4].copy_from_slice(&w);
        }
    }
    for (row, sum_integer) in output.iter_mut().zip(integer_sum) {
        validate_row(row, joint_count)?;
        let sum = row.weights.iter().map(|w| f64::from(*w)).sum::<f64>();
        if all_integer && sum_integer != 65535 || !all_integer && (sum - 1.).abs() > 1e-5 {
            return Err(XorError::message("skin权重总和不符合glTF归一合同"));
        }
        // 只修规范允许的浮点舍入；不丢影响、不猜剩余权重。
        row.weights = row.weights.map(|w| (f64::from(w) / sum) as f32);
    }
    Ok(output)
}
pub(in crate::importers::model_importer) fn validate_row(
    row: &ModelSkinVertex,
    joints: usize,
) -> XorResult<()> {
    let mut used = BTreeSet::new();
    let mut sum = 0.;
    for (&j, &w) in row.joints.iter().zip(&row.weights) {
        if j as usize >= joints || !w.is_finite() || w < 0. || w > 0. && !used.insert(j) {
            return Err(XorError::message("skin索引/权重/重复正影响错误"));
        }
        sum += f64::from(w);
    }
    if !sum.is_finite() || sum == 0. {
        return Err(XorError::message("skin权重不能全零"));
    }
    Ok(())
}
pub(in crate::importers::model_importer) fn binding(
    skin: u32,
    vertices: Vec<ModelSkinVertex>,
    positions: &[[f32; 3]],
    joint_count: usize,
) -> XorResult<ModelSkinBinding> {
    let joint_bounds = joint_bounds(&vertices, positions, joint_count)?;
    Ok(ModelSkinBinding {
        skin,
        vertices,
        joint_bounds,
    })
}
pub(in crate::importers::model_importer) fn joint_bounds(
    vertices: &[ModelSkinVertex],
    positions: &[[f32; 3]],
    joint_count: usize,
) -> XorResult<Vec<Option<ModelJointBounds>>> {
    joint_bounds_positions(vertices, positions.len(), |i| positions[i], joint_count)
}
pub(in crate::importers::model_importer) fn joint_bounds_positions(
    vertices: &[ModelSkinVertex],
    vertex_count: usize,
    position: impl FnMut(usize) -> [f32; 3],
    joint_count: usize,
) -> XorResult<Vec<Option<ModelJointBounds>>> {
    if vertices.len() != vertex_count {
        return Err(XorError::message("重排skin与geometry未配对"));
    }
    joint_bounds_rows(vertex_count, |i| vertices[i], position, joint_count)
}
/// 原slice、Model9和运行包逐行借用共同核；不复制完整positions/weight行。
pub(in crate::importers::model_importer) fn joint_bounds_rows(
    vertex_count: usize,
    mut row: impl FnMut(usize) -> ModelSkinVertex,
    mut position: impl FnMut(usize) -> [f32; 3],
    joint_count: usize,
) -> XorResult<Vec<Option<ModelJointBounds>>> {
    if vertex_count == 0 || joint_count == 0 || joint_count > 65536 {
        return Err(XorError::message("重排skin与geometry未配对"));
    }
    let mut bounds = vec![None::<ModelJointBounds>; joint_count];
    for i in 0..vertex_count {
        let row = row(i);
        let p = position(i);
        if p.iter().any(|v| !v.is_finite()) {
            return Err(XorError::message("skin位置非有限"));
        }
        validate_row(&row, joint_count)?;
        if (row.weights.iter().map(|w| f64::from(*w)).sum::<f64>() - 1.).abs() > 1e-5 {
            return Err(XorError::message("skin规范权重未归一"));
        }
        for (&j, &w) in row.joints.iter().zip(&row.weights) {
            if w == 0. {
                continue;
            }
            let bound = bounds[j as usize].get_or_insert(ModelJointBounds { min: p, max: p });
            for (axis, value) in p.into_iter().enumerate() {
                bound.min[axis] = bound.min[axis].min(value);
                bound.max[axis] = bound.max[axis].max(value);
            }
        }
    }
    Ok(bounds)
}
