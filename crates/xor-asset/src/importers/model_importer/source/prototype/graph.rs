//! 有界场景遍历与静态资格；复用原 f64 矩阵，不压平非均匀祖先链。
use super::*;
use std::collections::BTreeSet;

pub(super) struct Row {
    pub index: usize,
    pub ancestors: Vec<usize>,
    pub world: transform::Matrix,
}

pub(super) fn walk(
    document: &gltf::Document,
    scene_index: u32,
    limits: ModelImportLimits,
) -> XorResult<Vec<Row>> {
    let scene = document
        .scenes()
        .nth(scene_index as usize)
        .ok_or_else(|| XorError::message("原型选择的 scene_index 不存在"))?;
    let mut stack: Vec<_> = scene
        .nodes()
        .map(|node| (node, Vec::new(), transform::identity(1.0)))
        .collect();
    stack.reverse();
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    while let Some((node, ancestors, parent)) = stack.pop() {
        if ancestors.len() as u64 >= u64::from(limits.max_node_depth)
            || rows.len() as u64 >= u64::from(limits.max_records)
        {
            return Err(budget_error());
        }
        if !seen.insert(node.index()) {
            return Err(XorError::message("原型场景含循环或多父节点"));
        }
        let world = transform::multiply(parent, transform::local(node.clone())?);
        if !world.iter().flatten().all(|value| value.is_finite()) {
            return Err(XorError::message("原型祖先变换溢出"));
        }
        let mut children_path = ancestors.clone();
        children_path.push(node.index());
        let children: Vec<_> = node.children().collect();
        for child in children.into_iter().rev() {
            stack.push((child, children_path.clone(), world));
        }
        rows.push(Row {
            index: node.index(),
            ancestors,
            world,
        });
    }
    Ok(rows)
}

pub(super) fn rejection(
    document: &gltf::Document,
    json: &serde_json::Value,
    index: usize,
) -> Option<String> {
    let node = document.nodes().nth(index)?;
    let raw = &json["nodes"][index];
    if node.skin().is_some() || raw.get("weights").is_some() {
        return Some("静态原型不接受 skin 或节点 morph weights".into());
    }
    if raw["extensions"].as_object().is_some_and(|e| !e.is_empty()) {
        return Some("静态原型不接受节点扩展".into());
    }
    if document.animations().any(|animation| {
        animation
            .channels()
            .any(|channel| channel.target().node().index() == index)
    }) {
        return Some("静态原型不能丢弃选中节点或祖先的动画".into());
    }
    if node.mesh().is_some_and(|mesh| {
        mesh.weights().is_some()
            || mesh
                .primitives()
                .any(|primitive| primitive.morph_targets().len() != 0)
    }) {
        return Some("静态原型不能丢弃 morph 几何".into());
    }
    None
}

pub(super) fn open(
    path: &Path,
    root: &Path,
    limits: ModelImportLimits,
) -> XorResult<(CapturedSource, ParsedSource)> {
    let mut capture = CapturedSource::new(path, Some(root), limits)?;
    if capture.main.starts_with(b"glTF") {
        return Err(XorError::message(
            "模型原型首版只支持文本 glTF，GLB 须先正式外置",
        ));
    }
    let parsed = capture.parse()?;
    strict::required_extensions(&parsed.json)?;
    capture.retain(
        (capture.main.len() as u64)
            .checked_mul(16)
            .ok_or_else(budget_error)?,
    )?;
    Ok((capture, parsed))
}
