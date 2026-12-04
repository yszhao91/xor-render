//! 冷路径从真实边界构建 Morton 簇/BVH 森林及来源→叶 CSR；不复制业务身份。
use super::{spatial, SpatialNode, SpatialTree, LEAF_ITEMS, ROOT_LEAVES};
use crate::canvas_wgpu::scene::{bounds::SceneBounds, mesh::SceneMesh};
use std::collections::HashMap;

impl SpatialTree {
    pub(in crate::canvas_wgpu::scene::visibility) fn build(
        mesh: &SceneMesh,
        bounds: &SceneBounds,
    ) -> Self {
        let build_started = web_time::Instant::now();
        let sources: HashMap<_, _> = bounds
            .world_records()
            .map(|(index, id, _)| (id, index as u32))
            .collect();
        let draw_sources = mesh
            .instance_objects
            .iter()
            .map(|id| {
                id.as_deref()
                    .and_then(|id| sources.get(id).copied())
                    .unwrap_or(u32::MAX)
            })
            .collect::<Vec<_>>();
        let mut ordered = draw_sources
            .iter()
            .enumerate()
            .map(|(draw, &source)| {
                let bound = (source != u32::MAX)
                    .then(|| bounds.world_at(source as usize))
                    .flatten();
                (spatial::morton(bound, bounds.root()), draw as u32)
            })
            .collect::<Vec<_>>();
        ordered.sort_unstable();
        let permutation = ordered
            .into_iter()
            .map(|(_, draw)| draw)
            .collect::<Vec<_>>();
        let leaves = permutation.len().div_ceil(LEAF_ITEMS).max(1);
        let leaf_base = leaves.next_power_of_two();
        let mut nodes = vec![SpatialNode::default(); leaf_base * 2];
        let mut source_leaves = Vec::with_capacity(permutation.len());
        for leaf in 0..leaf_base {
            let first = (leaf * LEAF_ITEMS).min(permutation.len());
            let end = (first + LEAF_ITEMS).min(permutation.len());
            let items = &permutation[first..end];
            for &draw in items {
                let source = draw_sources[draw as usize];
                if source != u32::MAX {
                    source_leaves.push((source, (leaf_base + leaf) as u32));
                }
            }
            nodes[leaf_base + leaf] = spatial::leaf(
                first as u32,
                end as u32,
                items.iter().map(|&draw| {
                    let source = draw_sources[draw as usize];
                    (source != u32::MAX)
                        .then(|| bounds.world_at(source as usize))
                        .flatten()
                }),
            );
        }
        for index in (1..leaf_base).rev() {
            nodes[index] = spatial::parent(index, nodes[index * 2], nodes[index * 2 + 1]);
        }
        let root_base = (leaf_base / ROOT_LEAVES).max(1);
        let root_span = leaf_base / root_base;
        let roots = (root_base..root_base + leaves.div_ceil(root_span))
            .map(|x| x as u32)
            .collect();
        source_leaves.sort_unstable();
        source_leaves.dedup();
        let mut offsets = vec![0_u32; bounds.len() + 1];
        for &(source, _) in &source_leaves {
            offsets[source as usize + 1] += 1;
        }
        for source in 1..offsets.len() {
            offsets[source] += offsets[source - 1];
        }
        Self {
            build_cpu_ns: build_started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64,
            nodes,
            permutation,
            roots,
            draw_sources,
            source_offsets: offsets,
            source_leaves: source_leaves.into_iter().map(|(_, leaf)| leaf).collect(),
        }
    }
}
