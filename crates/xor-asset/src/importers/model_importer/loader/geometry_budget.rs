//! 真实已保留几何与差值目录共同进入后续图片decoder/Cook联合额度。
use super::*;
pub(super) fn retained(meshes: &[MeshData], limits: ModelImportLimits) -> XorResult<u64> {
    meshes.iter().try_fold(0u64, |sum, mesh| {
        let morph = if mesh.morph_targets.is_empty() {
            0
        } else {
            model_morph_targets_working_bytes(&mesh.morph_targets)?.max(
                encoded_model_morph_targets_byte_len(
                    &mesh.morph_targets,
                    mesh.vertices.positions.len(),
                    limits,
                )?,
            )
        };
        sum.checked_add(
            morph
                + mesh.vertices.positions.len() as u64
                    * if mesh.vertices.uv1.is_empty() { 48 } else { 56 }
                + mesh.indices.len() as u64 * 4
                + mesh.skin_binding.as_ref().map_or(0, |s| {
                    s.vertices.len() as u64 * 48
                        + s.joint_bounds.len() as u64
                            * std::mem::size_of::<Option<ModelJointBounds>>() as u64
                })
                + if mesh.volume_transform.is_some() {
                    72
                } else {
                    0
                },
        )
        .ok_or_else(source::budget_error)
    })
}
