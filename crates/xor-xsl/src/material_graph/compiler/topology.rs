//! 非递归有界拓扑与深度；悬空、重复依赖及环不会进入后端。
use super::{
    BTreeMap, BTreeSet, MaterialGraphNode, MaterialGraphValueType, XorResult, error, typing,
};

pub(super) fn validate(
    directory: &BTreeMap<u32, &MaterialGraphNode>,
    max_depth: usize,
) -> XorResult<(Vec<u32>, BTreeMap<u32, MaterialGraphValueType>)> {
    let mut degrees = BTreeMap::new();
    let mut consumers = BTreeMap::<u32, Vec<u32>>::new();
    let mut ready = BTreeSet::new();
    for (&id, node) in directory {
        let references = node.operation.references();
        for reference in &references {
            if !directory.contains_key(reference) {
                return Err(error("节点引用不存在"));
            }
            consumers.entry(*reference).or_default().push(id);
        }
        degrees.insert(id, references.len());
        if references.is_empty() {
            ready.insert(id);
        }
    }
    let mut order = Vec::with_capacity(directory.len());
    let mut types = BTreeMap::new();
    let mut depths = BTreeMap::new();
    let mut sample_dependencies = BTreeMap::new();
    while let Some(id) = ready.pop_first() {
        let node = directory[&id];
        let references = node.operation.references();
        // 显式梯度必须在图selector/discard之前计算；坐标不能依赖任何采样结果。
        if let super::MaterialGraphOperation::Sample { uv: Some(uv), .. } = &node.operation
            && sample_dependencies[uv]
        {
            return Err(error("Sample坐标的传递依赖不能包含Sample"));
        }
        let samples = matches!(
            node.operation,
            super::MaterialGraphOperation::Sample { .. }
                | super::MaterialGraphOperation::TerrainSample { .. }
                | super::MaterialGraphOperation::TerrainArmSample { .. }
        ) || references.iter().any(|id| sample_dependencies[id]);
        sample_dependencies.insert(id, samples);
        let depth = references
            .iter()
            .map(|id| depths[id])
            .max()
            .unwrap_or(0usize)
            + 1;
        if depth > max_depth {
            return Err(error("拓扑深度超过首用边界"));
        }
        types.insert(id, typing::infer(&node.operation, &types)?);
        depths.insert(id, depth);
        order.push(id);
        for consumer in consumers.get(&id).into_iter().flatten() {
            let remaining = degrees.get_mut(consumer).expect("消费者来自同一目录");
            *remaining -= 1;
            if *remaining == 0 {
                ready.insert(*consumer);
            }
        }
    }
    if order.len() != directory.len() {
        return Err(error("图含循环引用"));
    }
    Ok((order, types))
}
