//! 无文件写入的模型作者计划；捕获、静态准入及外源证明复用原 Importer 所有者。
use super::*;
use std::collections::BTreeSet;

/// 生成正常 glTF 副本；发布后仍须正式 Cook，不以计划完成代替 Ready。
pub fn plan_model_prototype(
    path: &Path,
    project_root: &Path,
    destination_project_path: &str,
    recipe: &ModelPrototypeRecipe,
    limits: ModelImportLimits,
) -> XorResult<ModelPrototypePlan> {
    if recipe.version != 1 {
        return Err(XorError::message("模型原型配方版本必须为 1"));
    }
    let destination = references::destination(destination_project_path)?.join("/");
    let (mut capture, parsed) = graph::open(path, project_root, limits)?;
    let main = capture.proof()?.main;
    if main.sha256 != recipe.expected_source_sha256 {
        return Err(XorError::message("模型来源已变化，请重新查询节点后制作"));
    }
    if main.project_path == destination {
        return Err(XorError::message("模型原型不能覆盖原来源"));
    }
    let rows = graph::walk(&parsed.gltf.document, recipe.scene_index, limits)?;
    let root = rows
        .iter()
        .find(|row| row.index == recipe.node_index as usize)
        .ok_or_else(|| XorError::message("原型节点不属于所选 scene"))?;
    let included: BTreeSet<_> = rows
        .iter()
        .filter(|row| row.index == root.index || row.ancestors.contains(&root.index))
        .map(|row| row.index)
        .chain(root.ancestors.iter().copied())
        .collect();
    for &node in &included {
        if let Some(reason) = graph::rejection(&parsed.gltf.document, &parsed.json, node) {
            return Err(XorError::message(reason));
        }
    }
    // 两份 Value、追加节点与序列化/权威验证的保守工作域先准入。
    capture.retain(main.bytes.checked_mul(64).ok_or_else(budget_error)?)?;
    let mut json = parsed.json.clone();
    let selected_source_nodes = branch::append(&mut json, &rows, recipe, limits)?;
    let candidate = serde_json::to_vec(&json).map_err(io_error)?;
    if candidate.len() as u64 > limits.max_json_bytes {
        return Err(budget_error());
    }
    let document = super::super::validation::parse(&candidate)?;
    let settings = ModelImportSettings::default();
    let selection = scene::select(&document.document, &json, &settings, limits)?;
    if selection.items.is_empty() {
        return Err(XorError::message("选中完整子树没有可制作的真实网格"));
    }
    let textures: Vec<_> = document.document.textures().collect();
    let used = strict::selected(&document.document, &json, &selection, &settings, &textures)?;
    // 原捕获器仅读取实际选中 buffer，未使用图库的缺失图片不阻断此原型。
    let _buffers = capture.buffers(&document, &used.buffers)?;
    let materials = material::collect(
        &document.document,
        &json,
        &used.materials,
        used.default_material,
        &textures,
    )?;
    let images: BTreeSet<_> = materials
        .iter()
        .flat_map(MaterialData::texture_references)
        .map(|reference| reference.image)
        .collect();
    for image in images {
        let image = document
            .document
            .images()
            .nth(image as usize)
            .ok_or_else(|| XorError::message("模型原型引用图片不存在"))?;
        if let gltf::image::Source::Uri { uri, .. } = image.source() {
            let _captured = capture.uri(uri, None)?;
        }
    }
    let source_proof = capture.proof()?;
    references::rewrite(&mut json, &main.project_path, &destination)?;
    let gltf_json = serde_json::to_vec(&json).map_err(io_error)?;
    if gltf_json.len() as u64 > limits.max_json_bytes
        || gltf_json.len() as u64 > limits.max_output_bytes
    {
        return Err(budget_error());
    }
    // URI 改写后再次走原权威文档验证，不把无效作者产物交给发布者。
    super::super::validation::parse(&gltf_json)?;
    Ok(ModelPrototypePlan {
        destination_project_path: destination,
        gltf_json,
        selected_source_nodes,
        selected_mesh_occurrence_count: selection.items.len() as u32,
        selected_primitive_count: selection
            .items
            .iter()
            .map(|item| {
                document
                    .document
                    .meshes()
                    .nth(item.mesh as usize)
                    .expect("同源 mesh")
                    .primitives()
                    .len() as u32
            })
            .sum(),
        external_project_paths: source_proof
            .external
            .iter()
            .map(|p| p.project_path.clone())
            .collect(),
        source_proof,
    })
}
