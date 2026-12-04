//! CPU 空间合同与真实 Shader ABI；GPU 是否消费由独立设备专项验证。
use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use crate::canvas_wgpu::scene::{
    bounds::SceneBounds,
    mesh::{PrimitiveMeshes, SceneMesh},
};
use std::collections::{HashMap, HashSet};

mod refit_density;

fn fixture(count: usize) -> (CanvasSceneSnapshot, SceneBounds, SceneMesh) {
    let snapshot = CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("source-{i}"), CanvasSceneShape::Cube);
                object.position = [(i % 17) as f32 * 10.0, (i / 17) as f32 * 10.0, 0.0];
                object
            })
            .collect(),
        ..Default::default()
    };
    let bounds = SceneBounds::build(&snapshot, &PrimitiveMeshes::new(), &HashMap::new()).unwrap();
    let mesh = SceneMesh {
        instance_objects: snapshot
            .objects
            .iter()
            .map(|o| Some(o.id.clone()))
            .collect(),
        ..Default::default()
    };
    (snapshot, bounds, mesh)
}

fn assert_contains_sources(tree: &SpatialTree, bounds: &SceneBounds) {
    for node in tree.nodes.iter().skip(1) {
        for &draw in &tree.permutation[node.links[2] as usize..node.links[3] as usize] {
            let source = tree.draw_sources[draw as usize];
            if source == u32::MAX {
                assert_eq!(node.minimum[3], 0.0);
                continue;
            }
            if let Some(bound) = bounds.world_at(source as usize) {
                for axis in 0..3 {
                    assert!(node.minimum[axis] <= bound.minimum[axis]);
                    assert!(node.maximum[axis] >= bound.maximum[axis]);
                }
            } else {
                assert_eq!(node.minimum[3], 0.0);
            }
        }
    }
}

#[test]
fn spatial_forest_partitions_original_draws_and_keeps_unknown_bounds() {
    for count in [0, 1, 63, 64, 65, 255, 256, 257, 1025] {
        let (_, bounds, mut mesh) = fixture(count);
        // 同源多子网格和工具没有额外业务身份；每个原 draw 必须仍恰好出现一次。
        if count > 0 {
            mesh.instance_objects.push(mesh.instance_objects[0].clone());
        }
        mesh.instance_objects.push(None);
        let tree = SpatialTree::build(&mesh, &bounds);
        let mut ids = tree.permutation.clone();
        ids.sort_unstable();
        assert_eq!(
            ids,
            (0..mesh.instance_objects.len() as u32).collect::<Vec<_>>()
        );
        let mut next = 0;
        for &root in &tree.roots {
            let range = tree.nodes[root as usize].links;
            assert_eq!(range[2], next);
            assert!(range[3] - range[2] <= 256);
            next = range[3];
        }
        assert_eq!(next as usize, mesh.instance_objects.len());
        assert_contains_sources(&tree, &bounds);
        for pair in tree.source_offsets.windows(2) {
            let leaves = &tree.source_leaves[pair[0] as usize..pair[1] as usize];
            assert_eq!(leaves.iter().collect::<HashSet<_>>().len(), leaves.len());
        }
    }
}

#[test]
fn local_refit_preserves_permutation_and_reaches_moved_sources() {
    let (mut snapshot, mut bounds, mut mesh) = fixture(1025);
    mesh.instance_objects.extend([
        Some(snapshot.objects[13].id.clone()),
        Some(snapshot.objects[13].id.clone()),
    ]);
    let mut tree = SpatialTree::build(&mesh, &bounds);
    let permutation = tree.permutation.clone();
    snapshot.objects[13].position = [100000.0, -10000.0, 250.0];
    let changes = bounds
        .plan_delta(&snapshot, &HashSet::from([13]))
        .unwrap()
        .unwrap();
    let plan = tree.plan_refit(&bounds, &changes);
    assert!(plan.nodes_visited < tree.nodes.len() as u64);
    assert!(
        plan.leaf_references_tested <= 192,
        "同源重复引用最多触及三个有限簇"
    );
    assert!(!plan.writes.is_empty());
    for (index, node) in plan.writes {
        tree.nodes[index] = node;
    }
    bounds.commit(changes);
    assert_contains_sources(&tree, &bounds);
    assert_eq!(tree.permutation, permutation);
    let stable = bounds
        .plan_delta(&snapshot, &HashSet::from([13]))
        .unwrap()
        .unwrap();
    let plan = tree.plan_refit(&bounds, &stable);
    assert_eq!(plan.nodes_visited + plan.leaf_references_tested, 0);
    assert!(plan.writes.is_empty());
}

#[test]
fn spatial_shader_validates_all_entries_and_node_abi() {
    assert_eq!(std::mem::size_of::<SpatialNode>(), 48);
    let source = super::super::shader_source::source(true);
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    assert_eq!(module.entry_points.len(), 6);
}
