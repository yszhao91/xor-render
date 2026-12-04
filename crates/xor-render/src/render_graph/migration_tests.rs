//! 从原图直接冻结DFS次序，并保留临时资源和缺失依赖行为。

use super::*;

fn empty_pass(graph: &mut RenderGraph, id: u64) {
    let actual = graph.add_pass(PassDesc {
        id: PassId::new(0),
        name: id.to_string(),
        inputs: vec![],
        outputs: vec![],
    });
    assert_eq!(actual, PassId::new(id));
}

#[test]
fn declared_dependency_order_and_removed_leaf_keep_their_original_results() {
    let mut graph = RenderGraph::new();
    for id in 1..=4 {
        empty_pass(&mut graph, id);
    }
    graph.nodes.get_mut(&PassId::new(1)).unwrap().dependencies =
        vec![PassId::new(3), PassId::new(2)];
    graph.nodes.get_mut(&PassId::new(3)).unwrap().dependencies = vec![PassId::new(4)];
    assert_eq!(
        graph.topological_sort().unwrap(),
        [4, 3, 2, 1].map(PassId::new)
    );
    graph.remove_pass(PassId::new(4));
    // 原协议把已删除但仍被引用的身份作为叶子输出；此次迁移不偷偷改掉该协议。
    assert_eq!(
        graph.topological_sort().unwrap(),
        [4, 3, 2, 1].map(PassId::new)
    );
    graph.nodes.get_mut(&PassId::new(2)).unwrap().dependencies = vec![PassId::new(1)];
    assert_eq!(
        graph.topological_sort().unwrap_err().to_string(),
        "Circular dependency detected in render graph"
    );
}

#[test]
#[ignore = "显式冻结64组实际DFS输出，不复制生产遍历"]
fn capture_render_dependency_orders() {
    for mask in 0..64 {
        let mut graph = RenderGraph::new();
        for id in 1..=4 {
            empty_pass(&mut graph, id);
        }
        let mut bit = 0;
        for source in 1..=4 {
            for target in source + 1..=4 {
                if mask & (1 << bit) != 0 {
                    graph
                        .nodes
                        .get_mut(&PassId::new(source))
                        .unwrap()
                        .dependencies
                        .push(PassId::new(target));
                }
                bit += 1;
            }
        }
        let order: Vec<_> = graph
            .topological_sort()
            .unwrap()
            .into_iter()
            .map(|node| node.0)
            .collect();
        println!("RENDER_ORDER mask={mask} ids={order:?}");
    }
}

#[test]
#[ignore = "显式测量原渲染排序CPU成本，不代替GPU帧率验收"]
fn profile_render_dependency_sorting() {
    use std::hint::black_box;
    use web_time::Instant;
    for count in [128, 512, 1024] {
        let mut graph = RenderGraph::new();
        for id in 1..=count {
            empty_pass(&mut graph, id);
        }
        for id in 1..count {
            graph.nodes.get_mut(&PassId::new(id)).unwrap().dependencies = vec![PassId::new(id + 1)];
        }
        let expected: Vec<_> = (1..=count).rev().map(PassId::new).collect();
        for round in 0..9 {
            let start = Instant::now();
            let order = black_box(&graph).topological_sort().unwrap();
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(black_box(order), expected);
            println!("RENDER_SORT nodes={count} round={round} ms={ms:.6}");
        }
    }
}
