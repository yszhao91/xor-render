//! morph bank与同node目标数量绑定；混合无target基元按规范视为全零。
use super::*;
pub(super) fn metadata(value: &serde_json::Value, version: u16) -> XorResult<()> {
    for mesh in value["meshes"].as_array().expect("目录已查") {
        if mesh
            .get("morph_targets")
            .is_some_and(|v| version < 11 || !v.is_object())
        {
            return Err(fail("morph银行需要Model11，不能显式null"));
        }
    }
    Ok(())
}
pub(super) fn headers(model: &ModelData) -> XorResult<u64> {
    model.meshes.iter().try_fold(0, |n, m| {
        checked_add(
            n,
            m.morph_targets.len() as u64 * std::mem::size_of::<ModelMorphTarget>() as u64,
        )
    })
}
pub(super) fn typed(mesh: &MeshData, node: &ModelDynamicNode) -> XorResult<()> {
    if !mesh.morph_targets.is_empty() && mesh.morph_targets.len() != node.morph_weights.len() {
        return Err(fail("morph基元与节点weight数不符"));
    }
    Ok(())
}
pub(super) fn bank(mesh: &schema::Mesh, data: &[u8], limits: ModelImportLimits) -> XorResult<u64> {
    let Some(span) = mesh.morph_targets else {
        return Ok(0);
    };
    let plan = super::super::morph::plan_model_morph_targets(bytes_slice(data, span)?, limits)?;
    if plan.vertex_count() != mesh.vertices as usize {
        return Err(fail("morph顶点配对不符"));
    }
    Ok(plan.target_count() as u64 * std::mem::size_of::<ModelMorphTarget>() as u64)
}
pub(super) fn borrowed(mesh: &schema::Mesh, data: &[u8], node: &ModelDynamicNode) -> XorResult<()> {
    if let Some(span) = mesh.morph_targets {
        let plan = super::super::morph::plan_model_morph_targets(
            bytes_slice(data, span)?,
            Default::default(),
        )?;
        if plan.target_count() != node.morph_weights.len() {
            return Err(fail("借用morph/weight配对不符"));
        }
    }
    Ok(())
}
