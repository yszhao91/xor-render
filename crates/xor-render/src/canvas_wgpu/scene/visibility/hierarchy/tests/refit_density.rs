//! 密度切换后全节点与独立同拓扑重算一致，预检不得修改当前树。
use super::*;

fn recompute_nodes(tree: &SpatialTree, bounds: &SceneBounds) -> Vec<SpatialNode> {
    let mut expected = tree.nodes.clone();
    let leaf_base = expected.len() / 2;
    for node in &mut expected[leaf_base..] {
        *node = spatial::leaf(
            node.links[2],
            node.links[3],
            tree.permutation[node.links[2] as usize..node.links[3] as usize]
                .iter()
                .map(|&draw| {
                    let source = tree.draw_sources[draw as usize];
                    (source != u32::MAX)
                        .then(|| bounds.world_at(source as usize))
                        .flatten()
                }),
        );
    }
    for index in (1..leaf_base).rev() {
        expected[index] = spatial::parent(index, expected[index * 2], expected[index * 2 + 1]);
    }
    expected
}

#[test]
fn density_threshold_refit_matches_every_recomputed_node_and_preserves_unknown_sources() {
    for count in [511, 512, 1024] {
        let (mut snapshot, _, mut mesh) = fixture(8192);
        snapshot.objects[7000].visible = false;
        let primitives = PrimitiveMeshes::new();
        let mut bounds = SceneBounds::build(&snapshot, &primitives, &HashMap::new()).unwrap();
        // 原始绘制引用含多个同源子网格、未知工具和隐藏来源，不能引入其他对象身份。
        mesh.instance_objects.extend([
            Some(snapshot.objects[0].id.clone()),
            None,
            Some(snapshot.objects[300].id.clone()),
        ]);
        let mut tree = SpatialTree::build(&mesh, &bounds);
        let permutation = tree.permutation.clone();
        let sources = (0..count).collect::<Vec<_>>();
        for phase in [0, 1] {
            for &source in &sources {
                let object = &mut snapshot.objects[source];
                object.position = if phase == 0 {
                    [100000.0 + source as f32, -10000.0, 250.0]
                } else {
                    [source as f32 * 0.1, 5.0, -3.0]
                };
                object.scale = [-2.0, 0.5, 3.0];
                object.rotation_degrees = [20.0, 35.0, -15.0];
            }
            let changes = bounds.plan_delta(&snapshot, &sources).unwrap().unwrap();
            let old = tree.nodes.clone();
            let plan = tree.plan_refit(&bounds, &changes);
            assert_eq!(tree.nodes, old, "预检不能写当前树");
            assert_eq!(plan.dense_lookup_capacity_bytes > 0, count >= 512);
            assert!(plan.leaf_references_tested > 0);
            let authoritative =
                SceneBounds::build(&snapshot, &primitives, &HashMap::new()).unwrap();
            let expected = recompute_nodes(&tree, &authoritative);
            for (index, node) in plan.writes {
                tree.nodes[index] = node;
            }
            bounds.commit(changes);
            assert_eq!(
                tree.nodes, expected,
                "全部叶及祖先、范围和unknown标志必须正确"
            );
            assert_eq!(tree.permutation, permutation);
        }
    }
}
