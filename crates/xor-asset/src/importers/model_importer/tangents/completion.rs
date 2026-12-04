//! Mikk缺角与生成零方向的独立冷恢复；精确有界目录，不平均或重算健康角。
use super::super::{geometry, ModelTangentDiagnostics, ModelTangentPolicy, VertexData};
use super::precision;
use xor_base::{XorError, XorResult};

struct Candidate {
    key: [u32; 8],
    tangent: Option<[f32; 4]>,
    ambiguous: bool,
    incidents: u32,
}
// 编译期保证新增incident字段仍被原每角64B目录额度覆盖，不暗增用户工作预算。
const _: () = assert!(core::mem::size_of::<Candidate>() <= 64);

pub(in crate::importers::model_importer) fn complete(
    vertices: &VertexData,
    indices: &[u32],
    generated: Vec<Option<[f32; 4]>>,
    policy: ModelTangentPolicy,
) -> XorResult<(Vec<[f32; 4]>, ModelTangentDiagnostics)> {
    let missing = generated.iter().filter(|t| t.is_none()).count();
    let mut report = ModelTangentDiagnostics {
        policy,
        missing_corners: u32::try_from(missing)
            .map_err(|_| XorError::message("模型切线缺角计数超过u32"))?,
        ..Default::default()
    };
    if missing != 0 && policy == ModelTangentPolicy::Strict {
        let corner = generated.iter().position(Option::is_none).expect("有缺角");
        return Err(XorError::message(format!(
            "normal texture所需面角切线退化，Strict拒绝：面{}角{}；可显式选择complete_uv_degenerate",
            corner / 3, corner % 3
        )));
    }
    let zeros = precision::validate_generated(vertices, indices, &generated, policy)?;
    // None与零Some共用目录，每条不超过64B；条目≤角数，不额外复制全场健康表。
    let mut candidates = Vec::new();
    candidates
        .try_reserve_exact(
            missing
                .checked_add(zeros)
                .ok_or_else(super::super::source::budget_error)?,
        )
        .map_err(super::super::source::io_error)?;
    for (corner, tangent) in generated.iter().enumerate() {
        if tangent.is_some_and(|t| !precision::is_zero(t)) {
            continue;
        }
        let face = &indices.as_chunks::<3>().0[corner / 3];
        let uv = uv_area(vertices, face);
        if !valid_geometry(vertices, face)
            || (tangent.is_none() && uv != 0.0)
            || (tangent.is_some() && uv == 0.0)
        {
            return Err(XorError::message(format!(
                "面{}角{}的Mikk退化不满足对应UV/有效几何恢复门禁",
                corner / 3,
                corner % 3
            )));
        }
        candidates.push(Candidate {
            key: key(vertices, indices[corner] as usize),
            tangent: None,
            ambiguous: false,
            incidents: 0,
        });
    }
    candidates.sort_unstable_by_key(|candidate| candidate.key);
    candidates.dedup_by_key(|candidate| candidate.key);
    // 仅非退化来源面的真实Mikk结果可作为候选；多个方向/手性冲突不可平均。
    if !candidates.is_empty() {
        for (face_index, face) in indices.as_chunks::<3>().0.iter().enumerate() {
            let donor_face = uv_area(vertices, face) != 0.0 && valid_geometry(vertices, face);
            for (corner, &source) in face.iter().enumerate() {
                let Ok(index) =
                    candidates.binary_search_by_key(&key(vertices, source as usize), |c| c.key)
                else {
                    continue;
                };
                let candidate = &mut candidates[index];
                candidate.incidents = candidate
                    .incidents
                    .checked_add(1)
                    .ok_or_else(super::super::source::budget_error)?;
                let Some(tangent) = generated[face_index * 3 + corner] else {
                    continue;
                };
                if !donor_face || precision::is_zero(tangent) {
                    continue;
                }
                if let Some(previous) = candidate.tangent {
                    candidate.ambiguous |= previous.map(bits) != tangent.map(bits);
                } else {
                    candidate.tangent = Some(tangent);
                }
            }
        }
    }
    let mut output = Vec::new();
    output
        .try_reserve_exact(indices.len())
        .map_err(super::super::source::io_error)?;
    for (face_index, face) in indices.as_chunks::<3>().0.iter().enumerate() {
        let actual = &generated[face_index * 3..face_index * 3 + 3];
        let donors = face.map(|source| {
            candidates
                .binary_search_by_key(&key(vertices, source as usize), |c| c.key)
                .ok()
                .and_then(|i| {
                    (!candidates[i].ambiguous)
                        .then_some(candidates[i].tangent)
                        .flatten()
                })
        });
        let (sign, inherit) = face_orientation(actual, &donors)?;
        for (corner, (&actual_tangent, &source)) in actual.iter().zip(face).enumerate() {
            if let Some(tangent) = actual_tangent {
                if precision::is_zero(tangent) {
                    let i = candidates
                        .binary_search_by_key(&key(vertices, source as usize), |c| c.key)
                        .expect("生成零角已进入同一有界目录");
                    if candidates[i].incidents != 1 {
                        return Err(XorError::message(
                            "生成零方向具有多个精确PN/UV贡献，不能按单面恢复",
                        ));
                    }
                    output.push(precision::recover(vertices, face, corner, tangent[3])?);
                    report.precision_recovered_corners += 1;
                } else {
                    output.push(tangent); // 不重新规范化、重算或改变任何健康Some的bits。
                }
            } else if let Some(tangent) = donors[corner].filter(|t| inherit && t[3] == sign) {
                output.push(tangent);
                report.inherited_corners += 1;
            } else {
                let mut tangent = geometry::untextured_tangent(vertices.normals[source as usize]);
                tangent[3] = sign;
                output.push(tangent);
                report.completed_corners += 1;
            }
        }
    }
    report.validate(indices.len())?;
    Ok((output, report))
}

/// 同面已有健康手性不可变；全缺面候选互相冲突时明确放弃继承。
fn face_orientation(
    actual: &[Option<[f32; 4]>],
    donors: &[Option<[f32; 4]>; 3],
) -> XorResult<(f32, bool)> {
    let mut sign = None;
    for tangent in actual.iter().flatten() {
        if sign.is_some_and(|s| s != tangent[3]) {
            return Err(XorError::message("Mikk同面健康切线手性不一致"));
        }
        sign = Some(tangent[3]);
    }
    if let Some(sign) = sign {
        return Ok((sign, true));
    }
    for tangent in donors.iter().flatten() {
        if sign.is_some_and(|s| s != tangent[3]) {
            return Ok((1.0, false));
        }
        sign = Some(tangent[3]);
    }
    Ok((sign.unwrap_or(1.0), true))
}
fn bits(value: f32) -> u32 {
    if value == 0.0 {
        0
    } else {
        value.to_bits()
    }
}
fn key(vertices: &VertexData, source: usize) -> [u32; 8] {
    let mut result = [0; 8];
    result[..3].copy_from_slice(&vertices.positions[source].map(bits));
    result[3..6].copy_from_slice(&vertices.normals[source].map(bits));
    result[6..].copy_from_slice(&vertices.uvs[source].map(bits));
    result
}
/// f64精确判零，不把接近零或f32下溢的非零作者UV面积伪装为退化。
fn uv_area(vertices: &VertexData, face: &[u32; 3]) -> f64 {
    let uv = face.map(|index| vertices.uvs[index as usize].map(f64::from));
    (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0])
}
fn valid_geometry(vertices: &VertexData, face: &[u32; 3]) -> bool {
    let p = face.map(|index| vertices.positions[index as usize].map(f64::from));
    let a: [f64; 3] = core::array::from_fn(|i| p[1][i] - p[0][i]);
    let b: [f64; 3] = core::array::from_fn(|i| p[2][i] - p[0][i]);
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let square = cross.iter().map(|v| v * v).sum::<f64>();
    square.is_finite() && square > 0.0
}
