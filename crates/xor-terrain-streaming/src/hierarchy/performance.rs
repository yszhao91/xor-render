//! 有限真实 CPU 计时；不替代正式发布包的 GPU/整帧性能验收。
use super::*;
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "CPU 预算观测：87381 节点，固定 profile，仅报告测量不设虚假硬件门槛"]
fn selection_budget_scaling_probe() {
    let count = 87_381;
    let nodes = (0..count)
        .map(|index| TileNode {
            center: [1_737_400., 0., 0.],
            radius: 100.,
            geometric_error: 10.,
            content: Some(format!("tile-{index}.glb")),
            children: (index * 4 + 1..index * 4 + 5)
                .filter(|i| *i < count)
                .collect(),
        })
        .collect();
    let tree = TileHierarchy::new(nodes, 0).unwrap();
    let view = TileView {
        position: [1_737_402., 0., 0.],
        height_pixels: 1080,
        maximum_error_pixels: 2.,
        projection: TileProjection::Perspective {
            vertical_fov_radians: 1.0,
        },
    };
    for limit in [1, 8192, 100_000] {
        let mut samples = Vec::new();
        let mut last = TileSelection::default();
        for iteration in 0..220 {
            let start = Instant::now();
            let result = tree
                .select(
                    black_box(&[view]),
                    TileSelectionBudget {
                        maximum_visited: limit,
                        maximum_requests: 256,
                    },
                    |_| true,
                    |_, _| true,
                )
                .unwrap();
            let elapsed = start.elapsed().as_secs_f64() * 1000.;
            assert!(result.complete && result.visited <= limit);
            if iteration >= 20 {
                samples.push(elapsed);
            }
            last = black_box(result);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "nodes={count}, visit_budget={limit}, visited={}, selected={}, p50_ms={:.6}, p95_ms={:.6}, p99_ms={:.6}, max_ms={:.6}",
            last.visited,
            last.selected.len(),
            samples[99],
            samples[189],
            samples[197],
            samples[199]
        );
    }
}
