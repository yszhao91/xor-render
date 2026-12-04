//! joint顺序严格沿skin.joints，IBM先于joint global；缺省IBM是规范单位阵。
use super::*;
pub(super) fn load(
    document: &gltf::Document,
    selection: &scene::Selection,
    nodes: &BTreeMap<u32, u32>,
    node_graph: &[ModelDynamicNode],
    buffers: &[gltf::buffer::Data],
) -> XorResult<(Vec<ModelSkin>, BTreeMap<u32, u32>)> {
    let used = document
        .nodes()
        .filter(|n| selection.nodes.contains(&n.index()))
        .filter_map(|n| n.skin().map(|s| s.index()))
        .collect::<BTreeSet<_>>();
    let mut skins = Vec::with_capacity(used.len());
    let mut directory = BTreeMap::new();
    for skin in document.skins().filter(|s| used.contains(&s.index())) {
        let joints = skin
            .joints()
            .map(|n| {
                nodes
                    .get(&(n.index() as u32))
                    .copied()
                    .ok_or_else(|| XorError::message("joint及非joint祖先必须位于选中scene"))
            })
            .collect::<XorResult<Vec<_>>>()?;
        if joints.is_empty()
            || joints.len() > u16::MAX as usize + 1
            || joints.iter().copied().collect::<BTreeSet<_>>().len() != joints.len()
        {
            return Err(XorError::message("skin joints为空、重复或超过u16范围"));
        }
        if let Some(root) = skin.skeleton() {
            if !nodes.contains_key(&(root.index() as u32)) {
                return Err(XorError::message("skin skeleton不在选中scene"));
            }
        }
        if let Some(root) = skin.skeleton() {
            let root = nodes[&(root.index() as u32)];
            for &joint in &joints {
                let mut cursor = Some(joint);
                let mut found = false;
                while let Some(node) = cursor {
                    if node == root {
                        found = true;
                        break;
                    }
                    cursor = node_graph[node as usize].parent;
                }
                if !found {
                    return Err(XorError::message("skeleton必须是joint公共祖先或其祖先"));
                }
            }
        }
        let matrices = if let Some(accessor) = skin.inverse_bind_matrices() {
            use gltf::accessor::{DataType, Dimensions};
            if accessor.data_type() != DataType::F32
                || accessor.dimensions() != Dimensions::Mat4
                || accessor.normalized()
                || accessor.count() < joints.len()
            {
                return Err(XorError::message("IBM必须是覆盖全部joint的FLOAT MAT4"));
            }
            skin.reader(|b| buffers.get(b.index()).map(|d| d.0.as_slice()))
                .read_inverse_bind_matrices()
                .ok_or_else(|| XorError::message("IBM reader失败"))?
                .take(joints.len())
                .map(|m| m.map(|v| v.map(f64::from)))
                .collect()
        } else {
            vec![
                core::array::from_fn(|c| core::array::from_fn(|r| if c == r { 1. } else { 0. }));
                joints.len()
            ]
        };
        directory.insert(skin.index() as u32, skins.len() as u32);
        skins.push(ModelSkin {
            source_index: skin.index() as u32,
            joints,
            inverse_bind_matrices: matrices,
        });
    }
    Ok((skins, directory))
}
