//! 密度阈值、未变化与显式未知边界的查询语义。
use super::*;

#[test]
fn lookup_threshold_preserves_sparse_none_and_dense_source_semantics() {
    for (sources, count, dense) in [
        (4096, 255, false),
        (4096, 256, true),
        (8192, 511, false),
        (8192, 512, true),
        (64, 0, false),
    ] {
        let lookup = ChangedBounds::new(
            sources,
            count,
            (0..count).map(|source| {
                (
                    source,
                    (source % 3 != 0).then_some(SceneAabb {
                        minimum: [source as f32; 3],
                        maximum: [source as f32 + 1.0; 3],
                        occlusion_padding: None,
                    }),
                )
            }),
        );
        assert_eq!(lookup.dense_capacity_bytes() > 0, dense);
        let mut visited = Vec::new();
        lookup.for_each_source(|source| visited.push(source));
        visited.sort_unstable();
        assert_eq!(visited, (0..count).collect::<Vec<_>>());
        for source in 0..sources {
            if source >= count {
                assert_eq!(lookup.get(source), None);
            } else if source % 3 == 0 {
                assert_eq!(lookup.get(source), Some(None));
            } else {
                assert_eq!(
                    lookup.get(source).unwrap().unwrap().minimum,
                    [source as f32; 3]
                );
            }
        }
        if dense {
            assert!(lookup.dense_capacity_bytes() >= sources as u64 * 4);
        }
    }
}
