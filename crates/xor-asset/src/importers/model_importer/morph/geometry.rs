//! 保序corner展开：每个target/UV1/skin同一映射，不按基态元组误合并不同形变。
use super::*;
pub(in crate::importers::model_importer) struct Input {
    pub positions: Vec<[f32; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
    pub tangents: Option<Vec<[f32; 4]>>,
    pub uvs: super::super::geometry::GeometryUvs,
    pub indices: Vec<u32>,
    pub skin: Option<Vec<ModelSkinVertex>>,
}

type CompletedMorph = (
    VertexData,
    Vec<u32>,
    ModelTangentDiagnostics,
    Option<Vec<ModelSkinVertex>>,
    Vec<ModelMorphTarget>,
);
pub(in crate::importers::model_importer) fn complete(
    input: Input,
    targets: Vec<ModelMorphTarget>,
    settings: &ModelImportSettings,
    needs_normal_map: bool,
) -> XorResult<CompletedMorph> {
    let count = input.positions.len();
    validate_model_morph_targets(&targets, count)?;
    if input.indices.iter().any(|i| *i as usize >= count)
        || input.normals.as_ref().is_some_and(|v| v.len() != count)
        || input.tangents.as_ref().is_some_and(|v| v.len() != count)
        || input.skin.as_ref().is_some_and(|v| v.len() != count)
        || [&input.uvs.uv0, &input.uvs.uv1]
            .into_iter()
            .any(|v| v.as_ref().is_some_and(|v| v.len() != count))
    {
        return Err(XorError::message("morph基础属性/索引数量未配对"));
    }
    let order = &input.indices;
    let expand3 = |values: &[[f32; 3]]| {
        order
            .iter()
            .map(|i| values[*i as usize])
            .collect::<Vec<_>>()
    };
    let positions = expand3(&input.positions);
    let normals = input.normals.as_deref().map(expand3);
    let tangents = input
        .tangents
        .as_ref()
        .map(|v| order.iter().map(|i| v[*i as usize]).collect::<Vec<_>>());
    let uv0 = input
        .uvs
        .uv0
        .as_ref()
        .map(|v| order.iter().map(|i| v[*i as usize]).collect::<Vec<_>>());
    let uv1 = input
        .uvs
        .uv1
        .as_ref()
        .map(|v| order.iter().map(|i| v[*i as usize]).collect::<Vec<_>>());
    let skin = input
        .skin
        .as_ref()
        .map(|v| order.iter().map(|i| v[*i as usize]).collect::<Vec<_>>());
    let sequential = (0..u32::try_from(order.len()).map_err(source::io_error)?).collect::<Vec<_>>();
    let run = |p, n, t, rows| {
        super::super::geometry::complete_deformed_uvs(
            p,
            n,
            t,
            super::super::geometry::GeometryUvs {
                uv0: uv0.clone(),
                uv1: uv1.clone(),
                normal_set: input.uvs.normal_set,
            },
            sequential.clone(),
            settings.generate_tangents,
            needs_normal_map,
            settings.tangent_policy,
            rows,
        )
    };
    let (base, indices, diagnostics, skin) =
        run(positions.clone(), normals.clone(), tangents.clone(), skin)?;
    let generated_n = normals.is_none();
    let generated_t = generated_n || tangents.is_none();
    let mut completed = Vec::with_capacity(targets.len());
    for target in targets {
        let p = if target.positions.is_empty() {
            Vec::new()
        } else {
            expand3(&target.positions)
        };
        let mut n = if target.normals.is_empty() {
            Vec::new()
        } else {
            expand3(&target.normals)
        };
        let mut t = if target.tangents.is_empty() {
            Vec::new()
        } else {
            expand3(&target.tangents)
        };
        if generated_n || generated_t {
            let displaced_p = positions
                .iter()
                .enumerate()
                .map(|(i, b)| add(*b, p.get(i).copied().unwrap_or([0.; 3])))
                .collect();
            let displaced_n = normals.as_ref().map(|values| {
                values
                    .iter()
                    .enumerate()
                    .map(|(i, b)| add(*b, n.get(i).copied().unwrap_or([0.; 3])))
                    .collect()
            });
            // 基态已生成T时目标也同算法生成，不能拿作者缺通道当0覆盖该生成合同。
            let (shape, _, _, _) = run(displaced_p, displaced_n, None, None)?;
            if generated_n {
                n = difference(&shape.normals, &base.normals);
            }
            if generated_t {
                t = shape
                    .tangents
                    .iter()
                    .zip(&base.tangents)
                    .map(|(s, b)| [s[0] - b[0], s[1] - b[1], s[2] - b[2]])
                    .collect();
            }
        }
        completed.push(ModelMorphTarget {
            positions: p,
            normals: n,
            tangents: t,
        });
    }
    validate_model_morph_targets(&completed, base.positions.len())?;
    Ok((base, indices, diagnostics, skin, completed))
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|i| a[i] + b[i])
}
fn difference(a: &[[f32; 3]], b: &[[f32; 3]]) -> Vec<[f32; 3]> {
    a.iter()
        .zip(b)
        .map(|(a, b)| core::array::from_fn(|i| a[i] - b[i]))
        .collect()
}
