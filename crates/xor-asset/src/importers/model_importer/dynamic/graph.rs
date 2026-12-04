//! 完整选中节点图；索引身份与显示名称无关，零scale保持合法。
use super::*;
pub(super) fn nodes(
    document: &gltf::Document,
    json: &serde_json::Value,
    selection: &scene::Selection,
) -> XorResult<(Vec<ModelDynamicNode>, BTreeMap<u32, u32>)> {
    let directory = selection
        .nodes
        .iter()
        .enumerate()
        .map(|(i, &s)| (s as u32, i as u32))
        .collect::<BTreeMap<_, _>>();
    let mut parents = BTreeMap::new();
    for node in document
        .nodes()
        .filter(|n| selection.nodes.contains(&n.index()))
    {
        for child in node.children() {
            if parents
                .insert(child.index() as u32, directory[&(node.index() as u32)])
                .is_some()
            {
                return Err(XorError::message("动态节点多父不合法"));
            }
        }
    }
    let mut output = Vec::with_capacity(directory.len());
    for node in document
        .nodes()
        .filter(|n| selection.nodes.contains(&n.index()))
    {
        let raw = &json["nodes"][node.index()];
        let local = if let Some(matrix) = raw.get("matrix") {
            let values = numbers::<16>(matrix)?;
            ModelNodeTransform::Matrix(core::array::from_fn(|c| {
                core::array::from_fn(|r| values[c * 4 + r])
            }))
        } else {
            let (translation, rotation, scale) = node.transform().decomposed();
            ModelNodeTransform::Trs {
                translation,
                rotation,
                scale,
            }
        };
        output.push(ModelDynamicNode {
            morph_weights: morph::weights_for_node(&node, json)?,
            source_index: node.index() as u32,
            parent: parents.get(&(node.index() as u32)).copied(),
            local,
        });
    }
    Ok((output, directory))
}
fn numbers<const N: usize>(value: &serde_json::Value) -> XorResult<[f64; N]> {
    let values = value
        .as_array()
        .filter(|a| a.len() == N)
        .ok_or_else(|| XorError::message("节点matrix数量不符"))?;
    let mut result = [0.; N];
    for (dst, src) in result.iter_mut().zip(values) {
        *dst = src
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| XorError::message("节点matrix非有限"))?;
    }
    Ok(result)
}
