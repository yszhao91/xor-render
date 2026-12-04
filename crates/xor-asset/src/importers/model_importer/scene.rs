//! 只展开确定的静态场景；无节点网格库保留identity与独立源模式。
use super::*;
use std::collections::BTreeSet;
pub(super) struct Occurrence {
    pub node: Option<u32>,
    pub mesh: u32,
    pub matrix: transform::Matrix,
}
pub(super) struct Selection {
    pub kind: ModelSourceKind,
    pub scene: Option<u32>,
    pub nodes: BTreeSet<usize>,
    pub items: Vec<Occurrence>,
}
pub(super) fn select(
    document: &gltf::Document,
    json: &serde_json::Value,
    settings: &ModelImportSettings,
    limits: ModelImportLimits,
) -> XorResult<Selection> {
    let mut result = Selection {
        kind: ModelSourceKind::StaticScene,
        scene: None,
        nodes: BTreeSet::new(),
        items: Vec::new(),
    };
    let scene = if let Some(index) = settings.scene_index {
        Some(
            document
                .scenes()
                .nth(index as usize)
                .ok_or_else(|| XorError::message("指定scene_index不存在"))?,
        )
    } else if let Some(scene) = document.default_scene() {
        Some(scene)
    } else if document.scenes().len() == 1 {
        document.scenes().next()
    } else if document.scenes().len() > 1 {
        return Err(XorError::message("模型多scene且没有明确选择"));
    } else {
        None
    };
    let Some(scene) = scene else {
        if settings.dynamic || document.nodes().len() != 0 {
            return Err(XorError::message("模型有nodes却没有scene，不能猜选择"));
        }
        result.kind = ModelSourceKind::MeshLibrary;
        for mesh in document.meshes() {
            result.items.push(Occurrence {
                node: None,
                mesh: mesh.index() as u32,
                matrix: transform::identity(settings.scale),
            });
        }
        return Ok(result);
    };
    result.scene = Some(scene.index() as u32);
    if settings.dynamic {
        result.kind = ModelSourceKind::DynamicScene;
    }
    let mut stack = scene
        .nodes()
        .map(|node| (node, transform::identity(settings.scale), 1u32))
        .collect::<Vec<_>>();
    stack.reverse();
    while let Some((node, parent, depth)) = stack.pop() {
        if depth > limits.max_node_depth
            || result.nodes.len() as u64 >= u64::from(limits.max_records)
        {
            return Err(source::budget_error());
        }
        if !result.nodes.insert(node.index()) {
            return Err(XorError::message("选中场景节点cycle或多父重复"));
        }
        let raw = &json["nodes"][node.index()];
        if (!settings.dynamic && node.skin().is_some())
            || (!settings.dynamic && raw.get("weights").is_some())
            || raw["extensions"].as_object().is_some_and(|v| !v.is_empty())
        {
            return Err(XorError::message("StaticUv0不支持选中节点skin/morph/扩展"));
        }
        let world = if settings.dynamic {
            transform::identity(1.0)
        } else {
            transform::multiply(parent, transform::local(node.clone())?)
        };
        if let Some(mesh) = node.mesh() {
            result.items.push(Occurrence {
                node: Some(node.index() as u32),
                mesh: mesh.index() as u32,
                matrix: world,
            });
        }
        let children = node.children().collect::<Vec<_>>();
        for child in children.into_iter().rev() {
            stack.push((
                child,
                world,
                depth.checked_add(1).ok_or_else(source::budget_error)?,
            ));
        }
    }
    Ok(result)
}
