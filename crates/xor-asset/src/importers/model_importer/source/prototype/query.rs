//! 原来源节点查询，无全场景 Cook、后台线程或另一份目录状态。
use super::*;

/// 查询场景中的节点及来源身份；调用者负责将冷查询放到原后台任务。
pub fn query_model_nodes(
    path: &Path,
    project_root: &Path,
    limits: ModelImportLimits,
) -> XorResult<ModelNodeQuery> {
    let (mut capture, parsed) = graph::open(path, project_root, limits)?;
    // 所有结果和路径字符串纳入保守逻辑预算，不冒称第三方解析器 RSS。
    let directory = (parsed.gltf.document.nodes().len() as u64)
        .checked_mul(parsed.gltf.document.scenes().len() as u64)
        .and_then(|n| n.checked_mul(u64::from(limits.max_node_depth) * 8 + 512))
        .ok_or_else(budget_error)?;
    let names = (capture.main.len() as u64)
        .checked_mul(parsed.gltf.document.scenes().len() as u64)
        .ok_or_else(budget_error)?;
    capture.retain(directory.checked_add(names).ok_or_else(budget_error)?)?;
    let mut nodes = Vec::new();
    for scene in parsed.gltf.document.scenes() {
        for row in graph::walk(&parsed.gltf.document, scene.index() as u32, limits)? {
            if nodes.len() as u64 >= u64::from(limits.max_records) {
                return Err(budget_error());
            }
            let node = parsed
                .gltf
                .document
                .nodes()
                .nth(row.index)
                .expect("同次目录节点");
            let mesh = node.mesh();
            let material_indices = mesh
                .as_ref()
                .map(|mesh| {
                    mesh.primitives()
                        .map(|primitive| primitive.material().index().map(|n| n as u32))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            nodes.push(ModelNodeSummary {
                scene_index: scene.index() as u32,
                node_index: row.index as u32,
                name: node.name().map(str::to_string),
                ancestor_indices: row.ancestors.into_iter().map(|n| n as u32).collect(),
                world_matrix: row.world,
                mesh_index: mesh.map(|m| m.index() as u32),
                primitive_count: material_indices.len() as u32,
                material_indices,
                static_rejection: graph::rejection(&parsed.gltf.document, &parsed.json, row.index),
            });
        }
    }
    Ok(ModelNodeQuery {
        source_proof: capture.proof()?,
        nodes,
    })
}
