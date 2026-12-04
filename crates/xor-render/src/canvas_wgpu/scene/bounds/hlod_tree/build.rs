//! 冷边界树只借已有AABB，不复制顶点/三角形。
use super::*;
use crate::canvas_wgpu::scene::hlod::membership::HlodMembership;

impl HlodBoundsTree {
    pub(in crate::canvas_wgpu::scene::bounds) fn build(
        membership: &HlodMembership,
        mut source_bound: impl FnMut(usize) -> Option<SceneAabb>,
        limit: u64,
    ) -> Result<Self, crate::canvas_wgpu::CanvasRenderError> {
        let mut result = Self {
            limit,
            ..Self::default()
        };
        let nodes = membership
            .groups
            .iter()
            .map(|g| (1 + g.sources.len() + g.children.len()).next_power_of_two() * 2)
            .sum::<usize>();
        if (nodes as u64).saturating_mul(128) > limit {
            return Err(
                crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
                    resource: "HLOD冷边界工作",
                    required_bytes: (nodes as u64).saturating_mul(128),
                    max_bytes: limit,
                },
            );
        }
        result
            .groups
            .try_reserve_exact(membership.groups.len())
            .map_err(|_| allocation())?;
        let count = membership.groups.iter().map(|g| 1 + g.sources.len()).sum();
        result
            .sources
            .try_reserve(count)
            .map_err(|_| allocation())?;
        let mut pending = Vec::new();
        let mut ready = Vec::new();
        pending
            .try_reserve_exact(membership.groups.len())
            .map_err(|_| allocation())?;
        ready
            .try_reserve_exact(membership.groups.len())
            .map_err(|_| allocation())?;
        for (index, group) in membership.groups.iter().enumerate() {
            let base = (1 + group.sources.len() + group.children.len()).next_power_of_two();
            let mut nodes = Vec::new();
            nodes
                .try_reserve_exact(base * 2)
                .map_err(|_| allocation())?;
            nodes.resize(
                base * 2,
                BoundNode {
                    bounds: None,
                    unknown: 0,
                },
            );
            for (slot, source) in std::iter::once(group.proxy)
                .chain(group.sources.iter().copied())
                .enumerate()
            {
                nodes[base + slot] = leaf(source.and_then(&mut source_bound));
                if let Some(source) = source {
                    result.sources.insert(source, (index, base + slot));
                }
            }
            result.groups.push(BoundGroup {
                nodes,
                base,
                parent: None,
                proxy: group.proxy,
            });
            pending.push(group.children.len());
            if group.children.is_empty() {
                ready.push(index);
            }
        }
        for (index, group) in membership.groups.iter().enumerate() {
            for (slot, &child) in group.children.iter().enumerate() {
                let node = result.groups[index].base + 1 + group.sources.len() + slot;
                result.groups[child].parent = Some((index, node));
            }
        }
        while let Some(index) = ready.pop() {
            let group = &mut result.groups[index];
            for node in (1..group.base).rev() {
                group.nodes[node] = branch(group.nodes[node * 2], group.nodes[node * 2 + 1]);
            }
            if let Some((parent, node)) = group.parent {
                let root = result.groups[index].nodes[1];
                result.groups[parent].nodes[node] = root;
                pending[parent] -= 1;
                if pending[parent] == 0 {
                    ready.push(parent);
                }
            }
        }
        Ok(result)
    }
}
