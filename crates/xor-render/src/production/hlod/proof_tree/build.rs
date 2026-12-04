//! 公共捕获与运行期冷编译使用同一树算法；成员顺序由配置摘要固定。
use super::*;
use crate::production::hlod::hash::CanonicalHash;
use crate::production::hlod::source_proof::map_hash;

impl HlodProofTree {
    pub(crate) fn build(
        groups: &[CanvasHlodGroup],
        mut object_digest: impl FnMut(&str) -> Result<[u8; 32], CanvasHlodError>,
        limit: u64,
    ) -> Result<Self, CanvasHlodError> {
        let members = groups
            .iter()
            .try_fold(0usize, |n, g| n.checked_add(1 + g.fine_objects.len()))
            .ok_or_else(|| capacity(u64::MAX, limit))?;
        let nodes = groups
            .iter()
            .try_fold(0usize, |n, g| {
                let leaves = 1usize
                    .checked_add(g.fine_objects.len())?
                    .checked_add(g.children.len())?;
                n.checked_add(leaves.checked_next_power_of_two()?.checked_mul(2)?)
            })
            .ok_or_else(|| capacity(u64::MAX, limit))?;
        let required = (nodes as u64)
            .checked_mul(std::mem::size_of::<ProofNode>() as u64)
            .and_then(|n| n.checked_add((members as u64).checked_mul(128)?))
            .ok_or_else(|| capacity(u64::MAX, limit))?;
        if required > limit {
            return Err(capacity(required, limit));
        }
        let mut index = HashMap::new();
        index
            .try_reserve(groups.len())
            .map_err(|_| CanvasHlodError::AllocationFailed("来源组索引"))?;
        for (i, group) in groups.iter().enumerate() {
            index.insert(group.id.as_str(), i);
        }
        let mut result = Self {
            groups: Vec::new(),
            members: HashMap::new(),
        };
        result
            .groups
            .try_reserve_exact(groups.len())
            .map_err(|_| CanvasHlodError::AllocationFailed("来源树目录"))?;
        result
            .members
            .try_reserve(members)
            .map_err(|_| CanvasHlodError::AllocationFailed("来源成员反向索引"))?;
        let mut used = required;
        for (i, group) in groups.iter().enumerate() {
            let leaves = 1 + group.fine_objects.len() + group.children.len();
            let base = leaves.next_power_of_two();
            let mut nodes = Vec::new();
            nodes
                .try_reserve_exact(base * 2)
                .map_err(|_| CanvasHlodError::AllocationFailed("来源树节点"))?;
            // padding是已知域分隔叶，不是假缺失对象。
            nodes.resize(
                base * 2,
                ProofNode {
                    digest: hash(0, &[0; 32], &[0; 32]),
                    invalid: 0,
                },
            );
            for (slot, id) in std::iter::once(&group.proxy_object)
                .chain(&group.fine_objects)
                .enumerate()
            {
                let value = match object_digest(id) {
                    Ok(value) => Some(value),
                    Err(CanvasHlodError::InvalidSource { .. }) => None,
                    Err(error) => return Err(error),
                };
                nodes[base + slot] = leaf(value);
                result.members.insert(id.clone(), (i, base + slot));
            }
            let mut h = CanonicalHash::new(&mut used, limit);
            h.value(&(
                &group.id,
                &group.proxy_object,
                &group.fine_objects,
                &group.children,
                group.switch_distance,
            ))
            .map_err(map_hash)?;
            result.groups.push(ProofGroup {
                config: h.finish(),
                nodes,
                base,
                parent: None,
            });
        }
        // 结构验证已证明森林；从叶组向根组处理，不用递归调用栈。
        let mut pending = Vec::new();
        pending
            .try_reserve_exact(groups.len())
            .map_err(|_| CanvasHlodError::AllocationFailed("来源树拓扑计数"))?;
        pending.extend(groups.iter().map(|g| g.children.len()));
        let mut ready = Vec::new();
        ready
            .try_reserve_exact(groups.len())
            .map_err(|_| CanvasHlodError::AllocationFailed("来源树拓扑"))?;
        for (i, group) in groups.iter().enumerate() {
            for (slot, id) in group.children.iter().enumerate() {
                result.groups[index[id.as_str()]].parent = Some((
                    i,
                    result.groups[i].base + 1 + group.fine_objects.len() + slot,
                ));
            }
            if pending[i] == 0 {
                ready.push(i);
            }
        }
        while let Some(i) = ready.pop() {
            let group = &mut result.groups[i];
            for node in (1..group.base).rev() {
                group.nodes[node] = branch(group.nodes[node * 2], group.nodes[node * 2 + 1]);
            }
            if let Some((parent, slot)) = group.parent {
                let digest = result.digest(i);
                result.groups[parent].nodes[slot] = leaf(digest);
                pending[parent] -= 1;
                if pending[parent] == 0 {
                    ready.push(parent);
                }
            }
        }
        Ok(result)
    }
}
