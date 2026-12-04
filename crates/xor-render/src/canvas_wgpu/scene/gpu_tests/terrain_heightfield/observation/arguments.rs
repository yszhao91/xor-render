//! 用实际间接命令、绑定页与顶点偏移复原原始格点，逐块对照作者拓扑。
use super::*;
use std::collections::BTreeSet;

/// 对每个视图的三个角点及线端点执行与索引绘制相同的寻址，包括非零 base_vertex。
pub(super) fn compare(actual: &WgpuCanvasRenderer, selected: &[u32], words: &[u32], views: usize) {
    let mesh = &actual.scene.mesh;
    let (_, assets) = fixture::input();
    let grid = &assets.terrain_grids[0];
    let fine = &assets.meshes[0];
    let bins = &mesh.lod.bins;
    // 此夹具为四个全可见 patch；一个 source 对应一个页内物理 bin。
    assert_eq!(bins.len(), grid.patches().len());
    let commands = words.as_chunks::<5>().0;
    for view in 0..views {
        let mut visited = BTreeSet::new();
        for (i, bin) in bins.iter().enumerate() {
            let draw = bin.sources.start as usize;
            assert!(visited.insert(draw));
            assert_eq!(bin.sources.len(), 1);
            let choice = selected[view * bins.len() + draw] as usize;
            let first = (view * 2) * bins.len() + i;
            let page = &mesh.geometry_pages[bin.geometry.page.0 as usize];
            let decode = |a: &[u32; 5]| -> Vec<u32> {
                assert_eq!(a[1], 1, "夹具中的可见地块恰被绘制一次");
                let base = i64::from(a[3] as i32);
                let start = a[2] as usize;
                page.indices[start..start + a[0] as usize]
                    .iter()
                    .map(|v| {
                        let vertex = page.vertices[usize::try_from(base + i64::from(*v)).unwrap()];
                        // 夹具为 33×9 个精确二进制分数 UV；与物理分页无关。
                        let [u, v] = vertex.uv;
                        (v * 8.).round() as u32 * 33 + (u * 32.).round() as u32
                    })
                    .collect()
            };
            let triangles = decode(&commands[first]);
            let edge_indices = decode(&commands[first + bins.len()]);
            let source = &fine.submeshes[draw];
            let start = source.index_start as usize;
            if choice == 0 {
                assert_eq!(
                    triangles,
                    fine.indices[start..start + source.index_count as usize]
                );
                assert_eq!(edge_indices, source.edge_indices.as_deref().unwrap());
            } else {
                // 两个相邻地块可共用同一模板；选择码与原格点原点共同决定最终顶点。
                let template = &grid.patches()[0].choices[choice].indices;
                let source_origin = fine.indices[start];
                let expected: Vec<_> = grid.coarse_templates()
                    [template.start as usize..template.end as usize]
                    .iter()
                    .map(|v| v + source_origin)
                    .collect();
                assert_eq!(triangles, expected, "每个远近级和接缝须指向自身格点");
                let mut edges = BTreeSet::new();
                for &[a, b, c] in expected.as_chunks::<3>().0 {
                    for (l, r) in [(a, b), (b, c), (c, a)] {
                        edges.insert((l.min(r), l.max(r)));
                    }
                }
                let pairs = edge_indices.as_chunks::<2>();
                assert!(pairs.1.is_empty());
                assert_eq!(pairs.0.len(), edges.len());
                assert_eq!(
                    pairs
                        .0
                        .iter()
                        .map(|&[a, b]| (a.min(b), a.max(b)))
                        .collect::<BTreeSet<_>>(),
                    edges
                );
            }
        }
    }
}
