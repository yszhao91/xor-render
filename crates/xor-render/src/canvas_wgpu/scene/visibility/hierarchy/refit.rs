//! Delta 只重算涉及的有限簇与祖先；预检阶段不修改当前树。
use super::refit_lookup::ChangedBounds;
use super::{SpatialNode, SpatialTree, spatial};
use crate::canvas_wgpu::scene::bounds::{BoundsChanges, SceneBounds};
use std::collections::{BTreeMap, BinaryHeap, HashSet};

pub(in crate::canvas_wgpu::scene) struct SpatialRefit {
    pub(super) changed_sources: u64,
    pub(super) writes: Vec<(usize, SpatialNode)>,
    pub(in crate::canvas_wgpu::scene) nodes_visited: u64,
    pub(in crate::canvas_wgpu::scene) leaf_references_tested: u64,
    pub(in crate::canvas_wgpu::scene) dense_lookup_capacity_bytes: u64,
}

impl SpatialRefit {
    pub(in crate::canvas_wgpu::scene) fn staging_bytes(&self) -> u64 {
        self.writes.len() as u64 * 56
    }
}

impl SpatialTree {
    pub(super) fn plan_refit(&self, bounds: &SceneBounds, changes: &BoundsChanges) -> SpatialRefit {
        let changed_records = || {
            bounds
                .changed_world_records(changes)
                .filter(|(source, next)| *next != bounds.world_at(*source))
        };
        // k规模预数保证只有真正变更的高密度输入才分配N目录；不复制N条AABB。
        let count = changed_records().count();
        let changed = ChangedBounds::new(bounds.len(), count, changed_records());
        let dense_lookup_capacity_bytes = changed.dense_capacity_bytes();
        let mut leaves = HashSet::new();
        changed.for_each_source(|source| {
            let first = self.source_offsets[source] as usize;
            let end = self.source_offsets[source + 1] as usize;
            leaves.extend(
                self.source_leaves[first..end]
                    .iter()
                    .map(|&leaf| leaf as usize),
            );
        });
        let mut updates = BTreeMap::new();
        let mut pending = BinaryHeap::new();
        let mut scheduled = HashSet::new();
        let mut nodes_visited = 0;
        let mut leaf_references_tested = 0;
        for leaf in leaves {
            let old = self.nodes[leaf];
            let items = &self.permutation[old.links[2] as usize..old.links[3] as usize];
            nodes_visited += 1;
            leaf_references_tested += items.len() as u64;
            let next = spatial::leaf(
                old.links[2],
                old.links[3],
                items.iter().map(|&draw| {
                    let source = self.draw_sources[draw as usize];
                    if source == u32::MAX {
                        None
                    } else {
                        changed
                            .get(source as usize)
                            .unwrap_or_else(|| bounds.world_at(source as usize))
                    }
                }),
            );
            if next != old {
                updates.insert(leaf, next);
                if leaf > 1 && scheduled.insert(leaf / 2) {
                    pending.push(leaf / 2);
                }
            }
        }
        // 堆索引最大的节点一定最深；父节点入队前其全部变更子节点已算完。
        while let Some(index) = pending.pop() {
            nodes_visited += 1;
            let child = |child: usize| updates.get(&child).copied().unwrap_or(self.nodes[child]);
            let next = spatial::parent(index, child(index * 2), child(index * 2 + 1));
            if next != self.nodes[index] {
                updates.insert(index, next);
                if index > 1 && scheduled.insert(index / 2) {
                    pending.push(index / 2);
                }
            }
        }
        SpatialRefit {
            changed_sources: count as u64,
            writes: updates.into_iter().collect(),
            nodes_visited,
            leaf_references_tested,
            dense_lookup_capacity_bytes,
        }
    }
}
