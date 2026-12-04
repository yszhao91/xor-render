//! 新拓扑边界分批复填当前权威bounds；未知父节点持续fail-open。
use super::*;
use crate::canvas_wgpu::scene::bounds::SceneBounds;
pub(super) struct WarmupPlan {
    pub(super) next: Option<Warmup>,
    pub(super) refit: super::super::SpatialRefit,
    pub(super) work: u32,
}
impl HierarchyState {
    pub(super) fn plan_warmup(&self, bounds: &SceneBounds, limit: u32) -> Option<WarmupPlan> {
        plan(&self.tree, self.warmup.as_ref()?, bounds, limit)
    }
}
pub(super) fn plan(
    tree: &SpatialTree,
    old: &Warmup,
    bounds: &SceneBounds,
    limit: u32,
) -> Option<WarmupPlan> {
    let leaf_base = tree.nodes.len() / 2;
    let mut cursor = old.cursor;
    let mut leaves_done = old.leaves_done;
    let mut updates = std::collections::BTreeMap::new();
    let mut work = 0u32;
    while work < limit {
        if !leaves_done {
            if cursor == tree.nodes.len() {
                leaves_done = true;
                cursor = leaf_base - 1;
                continue;
            }
            let node = tree.nodes[cursor];
            let first = node.links[2] as usize;
            let end = node.links[3] as usize;
            let cost = (end - first).max(1) as u32;
            if cost > limit - work {
                break;
            }
            let next = spatial::leaf(
                first as u32,
                end as u32,
                tree.permutation[first..end].iter().map(|&draw| {
                    let source = tree.draw_sources[draw as usize];
                    (source != u32::MAX)
                        .then(|| bounds.world_at(source as usize))
                        .flatten()
                }),
            );
            updates.insert(cursor, next);
            cursor += 1;
            work += cost;
        } else {
            if cursor == 0 {
                break;
            }
            let child = |i| updates.get(&i).copied().unwrap_or(tree.nodes[i]);
            updates.insert(
                cursor,
                spatial::parent(cursor, child(cursor * 2), child(cursor * 2 + 1)),
            );
            cursor -= 1;
            work += 1;
        }
    }
    Some(WarmupPlan {
        next: (!(leaves_done && cursor == 0)).then_some(Warmup {
            cursor,
            leaves_done,
        }),
        refit: super::super::SpatialRefit {
            changed_sources: 0,
            writes: updates.into_iter().collect(),
            nodes_visited: u64::from(work),
            leaf_references_tested: u64::from(work),
            dense_lookup_capacity_bytes: 0,
        },
        work,
    })
}
