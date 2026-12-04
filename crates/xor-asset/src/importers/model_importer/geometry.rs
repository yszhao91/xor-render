//! 冷导入完成真实面法线与切线，并按完整属性元组重新索引，保存硬边/UV缝/手性。
use super::*;
mod completion;
mod frame;
mod reindex;
mod untextured;
pub(super) use frame::untextured_tangent;
/// 真实几何完成结果；蒙皮属性与重索引后的同一顶点序列配对。
pub(super) type CompletedGeometry = (
    VertexData,
    Vec<u32>,
    ModelTangentDiagnostics,
    Option<Vec<ModelSkinVertex>>,
);
use frame::{face_normal, normalize};

/// 两个作者UV集合和normal槽的原始切线基选择；变换仍是材质状态。
pub(super) struct GeometryUvs {
    pub uv0: Option<Vec<[f32; 2]>>,
    pub uv1: Option<Vec<[f32; 2]>>,
    pub normal_set: u32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn complete_uvs(
    positions: Vec<[f32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    tangents: Option<Vec<[f32; 4]>>,
    uvs: GeometryUvs,
    indices: Vec<u32>,
    generate_tangents: bool,
    needs_normal_map: bool,
    tangent_policy: ModelTangentPolicy,
) -> XorResult<(VertexData, Vec<u32>, ModelTangentDiagnostics)> {
    let (vertices, indices, report, _) = complete_skinned_uvs(
        positions,
        normals,
        tangents,
        uvs,
        indices,
        generate_tangents,
        needs_normal_map,
        tangent_policy,
        None,
    )?;
    Ok((vertices, indices, report))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn complete_skinned_uvs(
    positions: Vec<[f32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    tangents: Option<Vec<[f32; 4]>>,
    uvs: GeometryUvs,
    indices: Vec<u32>,
    generate_tangents: bool,
    needs_normal_map: bool,
    tangent_policy: ModelTangentPolicy,
    skin: Option<Vec<ModelSkinVertex>>,
) -> XorResult<CompletedGeometry> {
    completion::complete(
        positions,
        normals,
        tangents,
        uvs,
        indices,
        generate_tangents,
        needs_normal_map,
        tangent_policy,
        skin,
        false,
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn complete_deformed_uvs(
    positions: Vec<[f32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    tangents: Option<Vec<[f32; 4]>>,
    uvs: GeometryUvs,
    indices: Vec<u32>,
    generate_tangents: bool,
    needs_normal_map: bool,
    tangent_policy: ModelTangentPolicy,
    skin: Option<Vec<ModelSkinVertex>>,
) -> XorResult<CompletedGeometry> {
    completion::complete(
        positions,
        normals,
        tangents,
        uvs,
        indices,
        generate_tangents,
        needs_normal_map,
        tangent_policy,
        skin,
        true,
    )
}
