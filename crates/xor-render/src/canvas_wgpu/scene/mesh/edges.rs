//! 三角网格到兼容性线框索引的确定性转换。

use std::collections::BTreeSet;
use std::ops::Range;
mod bounded;
mod builtin;
pub(in crate::canvas_wgpu::scene) use bounded::unique_edges_bounded;
pub(super) use builtin::{append_builtin_edges, builtin_edge_index_count};

/// 将三角形范围中的无向边去重后追加到同一索引缓冲区。
pub(super) fn append_unique_edges(indices: &mut Vec<u32>, triangles: Range<u32>) -> Range<u32> {
    let mut unique = BTreeSet::new();
    for pair in edge_pairs(&indices[triangles.start as usize..triangles.end as usize]) {
        unique.insert(pair);
    }
    let start = indices.len() as u32;
    indices.extend(unique.into_iter().flat_map(|(left, right)| [left, right]));
    start..indices.len() as u32
}

/// 普通网格和受限地形模板共用唯一无向边语义及退化边过滤。
fn edge_pairs(triangles: &[u32]) -> impl Iterator<Item = (u32, u32)> + '_ {
    triangles
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .filter_map(|(a, b)| (a != b).then_some((a.min(b), a.max(b))))
}

/// 将资产显式提供的局部线列表按共享顶点基址追加到场景索引缓冲区。
pub(super) fn append_explicit_edges(
    indices: &mut Vec<u32>,
    vertex_base: u32,
    edges: &[u32],
) -> Range<u32> {
    let start = indices.len() as u32;
    indices.extend(edges.iter().map(|index| vertex_base + *index));
    start..indices.len() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_triangle_edge_is_emitted_once() {
        let mut indices = vec![0, 1, 2, 2, 1, 3];
        let edges = append_unique_edges(&mut indices, 0..6);
        let emitted = &indices[edges.start as usize..edges.end as usize];
        assert_eq!(emitted.len(), 10);
        assert_eq!(
            emitted
                .as_chunks::<2>()
                .0
                .iter()
                .filter(|edge| *edge == &[1, 2])
                .count(),
            1
        );
    }

    #[test]
    fn degenerate_edges_are_ignored() {
        let mut indices = vec![0, 0, 1];
        let edges = append_unique_edges(&mut indices, 0..3);
        assert_eq!(&indices[edges.start as usize..edges.end as usize], &[0, 1]);
    }

    #[test]
    fn explicit_edges_apply_vertex_base_without_reclassification() {
        let mut indices = vec![9, 8, 7];
        let edges = append_explicit_edges(&mut indices, 10, &[0, 2, 2, 3]);
        assert_eq!(
            &indices[edges.start as usize..edges.end as usize],
            &[10, 12, 12, 13]
        );
    }

    #[test]
    fn bounded_edges_preserve_original_order_degenerates_and_joint_scratch_gate() {
        let triangles = [0, 1, 2, 2, 1, 3];
        let mut reference = triangles.to_vec();
        let range = append_unique_edges(&mut reference, 0..6);
        let expected = &reference[range.start as usize..range.end as usize];
        // 六个候选pair加五条唯一边；同时存活的scratch与输出不能分开放行。
        let budget = 6 * 8 + expected.len() as u64 * 4;
        assert_eq!(unique_edges_bounded(&triangles, budget).unwrap(), expected);
        assert!(unique_edges_bounded(&triangles, budget - 1).is_err());
        assert_eq!(unique_edges_bounded(&[0, 0, 1], 32).unwrap(), [0, 1]);
        assert!(unique_edges_bounded(&[0, 1], 1024).is_err());
        assert!(unique_edges_bounded(&[], 0).unwrap().is_empty());
    }
}
