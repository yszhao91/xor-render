use super::*;

fn node(id: usize, children: Vec<usize>) -> TileNode {
    TileNode {
        center: [0.; 3],
        radius: 1.,
        geometric_error: if children.is_empty() { 0. } else { 10. },
        content: Some(format!("{id}.glb")),
        children,
    }
}
fn tree() -> TileHierarchy {
    TileHierarchy::new(
        vec![
            node(0, vec![1, 2]),
            node(1, vec![3, 4]),
            node(2, vec![5, 6]),
            node(3, vec![]),
            node(4, vec![]),
            node(5, vec![]),
            node(6, vec![]),
        ],
        0,
    )
    .unwrap()
}
fn view() -> TileView {
    TileView {
        position: [0., 0., 5.],
        height_pixels: 1000,
        maximum_error_pixels: 2.,
        projection: TileProjection::Perspective {
            vertical_fov_radians: std::f64::consts::FRAC_PI_2,
        },
    }
}

#[test]
fn every_residency_combination_covers_all_leaves_or_reports_incomplete() {
    let tree = tree();
    // 独立四格覆盖 oracle：不复写遍历算法；父覆盖四格，子覆盖左右两格。
    let coverage = [0b1111, 0b0011, 0b1100, 0b0001, 0b0010, 0b0100, 0b1000];
    for mask in 0..128u32 {
        let result = tree
            .select(
                &[view()],
                Default::default(),
                |i| mask & (1 << i) != 0,
                |_, _| true,
            )
            .unwrap();
        let mut actual = 0;
        for selected in result.selected {
            assert_ne!(mask & (1 << selected), 0, "只能选 Ready 内容");
            assert_eq!(actual & coverage[selected], 0, "父子不能重叠");
            actual |= coverage[selected];
        }
        let mut possible = 0;
        for (i, bits) in coverage.iter().enumerate() {
            if mask & (1 << i) != 0 {
                possible |= bits;
            }
        }
        assert_eq!(result.complete, possible == 0b1111, "驻留掩码 {mask}");
        if result.complete {
            assert_eq!(actual, 0b1111);
        }
        assert!(result.requests.iter().all(|i| mask & (1 << i) == 0));
    }
}

#[test]
fn budgets_preserve_parent_and_bound_work() {
    for limit in 1..=7 {
        let result = tree()
            .select(
                &[view()],
                TileSelectionBudget {
                    maximum_visited: limit,
                    maximum_requests: 1,
                },
                |i| i == 0,
                |_, _| true,
            )
            .unwrap();
        assert!(result.complete);
        assert_eq!(result.selected, [0]);
        assert!(result.visited <= limit);
        assert!(result.requests.len() <= 1);
        assert!(result.budget_limited);
    }
}

#[test]
fn multiview_sse_and_world_translation_are_consistent() {
    let hierarchy = tree();
    let mut far = view();
    far.position[2] = 100_000.;
    let coarse = hierarchy
        .select(&[far], Default::default(), |_| true, |_, _| true)
        .unwrap();
    assert_eq!(coarse.selected, [0]);
    let fine = hierarchy
        .select(&[far, view()], Default::default(), |_| true, |_, _| true)
        .unwrap();
    assert_eq!(fine.selected, [3, 4, 5, 6]);
    let origin = [1_737_400., -3_000_000., 200_000.];
    let mut moved = hierarchy.nodes().to_vec();
    for node in &mut moved {
        node.center = origin;
    }
    let mut near = view();
    for (p, delta) in near.position.iter_mut().zip(origin) {
        *p += delta;
    }
    assert_eq!(
        TileHierarchy::new(moved, 0)
            .unwrap()
            .select(&[near], Default::default(), |_| true, |_, _| true)
            .unwrap(),
        hierarchy
            .select(&[view()], Default::default(), |_| true, |_, _| true)
            .unwrap()
    );
}

#[test]
fn invisible_children_do_not_require_loading_and_orthographic_ignores_distance() {
    let hierarchy = tree();
    let selection = hierarchy
        .select(
            &[view()],
            Default::default(),
            |i| i == 1,
            |i, _| i != 2 && i < 3,
        )
        .unwrap();
    // 两个孙节点被权威可见性排除：无需粗父制造额外可见内容。
    assert!(selection.complete);
    assert!(selection.selected.is_empty());
    let mut ortho = view();
    ortho.position[2] = 1e12;
    ortho.projection = TileProjection::Orthographic { vertical_size: 10. };
    assert_eq!(
        hierarchy
            .select(&[ortho], Default::default(), |_| true, |_, _| true)
            .unwrap()
            .selected,
        [3, 4, 5, 6]
    );
}

#[test]
fn rejects_invalid_topology_and_views() {
    assert!(TileHierarchy::new(vec![node(0, vec![0])], 0).is_err());
    assert!(TileHierarchy::new(vec![node(0, vec![1, 1]), node(1, vec![])], 0).is_err());
    assert!(TileHierarchy::new(vec![node(0, vec![]), node(1, vec![])], 0).is_err());
    let mut nodes = tree().nodes().to_vec();
    nodes[3].geometric_error = f64::NAN;
    assert!(TileHierarchy::new(nodes, 0).is_err());
    let mut invalid = view();
    invalid.height_pixels = 0;
    assert!(tree()
        .select(&[invalid], Default::default(), |_| true, |_, _| true)
        .is_err());
}

#[test]
fn shared_mesh_source_is_not_a_shared_tree_node() {
    let mut nodes = tree().nodes().to_vec();
    for node in &mut nodes {
        node.content = Some("shared.glb".into());
    }
    let hierarchy = TileHierarchy::new(nodes, 0).unwrap();
    let selected = hierarchy
        .select(&[view()], Default::default(), |_| true, |_, _| true)
        .unwrap();
    assert_eq!(selected.selected, [3, 4, 5, 6]);
}

#[test]
fn bounded_refinement_reserves_coarse_coverage_for_remaining_siblings() {
    let result = tree()
        .select(
            &[view()],
            TileSelectionBudget {
                maximum_visited: 5,
                maximum_requests: 8,
            },
            |_| true,
            |_, _| true,
        )
        .unwrap();
    assert!(result.complete && result.budget_limited);
    assert_eq!(result.visited, 5);
    assert_eq!(
        result.selected,
        [3, 4, 2],
        "左侧已细化，右侧保留粗块，不能全树退回根"
    );
}
