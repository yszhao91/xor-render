//! 保留原目录索引，只追加变换祖先和完整选择子树；原文档不发生删改。
use super::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn append(
    json: &mut Value,
    rows: &[graph::Row],
    recipe: &ModelPrototypeRecipe,
    limits: ModelImportLimits,
) -> XorResult<Vec<u32>> {
    let root = rows
        .iter()
        .find(|row| row.index == recipe.node_index as usize)
        .ok_or_else(|| XorError::message("原型 node_index 不属于指定场景"))?;
    let selected: BTreeSet<_> = rows
        .iter()
        .filter(|row| row.index == root.index || row.ancestors.contains(&root.index))
        .map(|row| row.index)
        .collect();
    let before = json["nodes"]
        .as_array()
        .ok_or_else(|| XorError::message("模型没有节点目录"))?;
    let original = before.len();
    let extra = selected
        .len()
        .checked_add(root.ancestors.len())
        .and_then(|n| n.checked_add(1))
        .ok_or_else(budget_error)?;
    let mut records = 0usize;
    for table in [
        "nodes",
        "scenes",
        "meshes",
        "materials",
        "textures",
        "images",
        "buffers",
        "bufferViews",
        "accessors",
        "animations",
        "skins",
    ] {
        records = records
            .checked_add(json[table].as_array().map_or(0, Vec::len))
            .ok_or_else(budget_error)?;
    }
    for mesh in json["meshes"].as_array().into_iter().flatten() {
        records = records
            .checked_add(mesh["primitives"].as_array().map_or(0, Vec::len))
            .ok_or_else(budget_error)?;
    }
    if records.checked_add(extra + 1).ok_or_else(budget_error)? as u64
        > u64::from(limits.max_records)
        || root.ancestors.len() + 2 > limits.max_node_depth as usize
    {
        return Err(budget_error());
    }
    let pivot = match recipe.origin {
        ModelPrototypeOrigin::Preserve => [0.0; 3],
        ModelPrototypeOrigin::NodeOrigin => [root.world[3][0], root.world[3][1], root.world[3][2]],
        ModelPrototypeOrigin::Explicit { position } => position,
    };
    if !pivot
        .iter()
        .all(|n| n.is_finite() && n.abs() <= f64::from(f32::MAX))
    {
        return Err(XorError::message("原型原点必须为有限 f32 范围的米制坐标"));
    }
    let mut appended = Vec::new();
    let mut map = BTreeMap::new();
    for source in root.ancestors.iter().chain(selected.iter()) {
        let id = original + appended.len();
        map.insert(*source, id);
        let value = if selected.contains(source) {
            before[*source].clone()
        } else {
            // 祖先只贡献空间变换，不将其旁支几何混入选中原型。
            let mut value = json!({});
            for key in [
                "matrix",
                "translation",
                "rotation",
                "scale",
                "name",
                "extras",
            ] {
                if let Some(field) = before[*source].get(key) {
                    value[key] = field.clone();
                }
            }
            value
        };
        appended.push(value);
    }
    for (source, destination) in &map {
        let children: Vec<_> = before[*source]["children"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|id| id.as_u64().and_then(|id| map.get(&(id as usize))).copied())
            .collect();
        let value = &mut appended[*destination - original];
        value
            .as_object_mut()
            .expect("已验证节点对象")
            .remove("children");
        if !children.is_empty() {
            value["children"] = json!(children);
        }
    }
    let first = *map
        .get(root.ancestors.first().unwrap_or(&root.index))
        .expect("分支根已克隆");
    let wrapper = original + appended.len();
    appended.push(json!({"translation": pivot.map(|n| -n), "children":[first],
        "name":"Model Prototype Origin"}));
    json["nodes"]
        .as_array_mut()
        .expect("已验证节点目录")
        .extend(appended);
    let scenes = json["scenes"]
        .as_array_mut()
        .ok_or_else(|| XorError::message("模型没有场景目录"))?;
    let scene = scenes.len();
    scenes.push(json!({"nodes":[wrapper],"extras":{"xor_model_prototype":{
        "schema":"xor-model-prototype/1", "source_scene":recipe.scene_index,
        "source_node":recipe.node_index, "source_sha256":recipe.expected_source_sha256,
        "origin":recipe.origin
    }}}));
    json["scene"] = json!(scene);
    Ok(selected.into_iter().map(|n| n as u32).collect())
}
