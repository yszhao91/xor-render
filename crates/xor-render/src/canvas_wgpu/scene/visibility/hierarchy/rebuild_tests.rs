//! 无Device的兼容重排计划：新树/保留资源容量、stats偏移及拒绝路径。
use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use crate::canvas_wgpu::scene::mesh::PrimitiveMeshes;
use std::collections::HashMap;

fn tree(count: usize) -> SpatialTree {
    let snapshot = CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube))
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
    SpatialTree::build(&mesh, &bounds)
}

#[test]
fn spatial_rebuild_cpu_plan_keeps_root_and_stats_layout_and_counts_only_replacement_tree() {
    for count in [0, 1, 65, 257, 1025] {
        let tree = tree(count);
        let old_capacity = tree.gpu_bytes();
        let expected_roots = tree.roots.len() as u32;
        let permutation = tree.permutation.clone();
        let roots = tree.roots.clone();
        let plan = SpatialRebuildPlan::new(
            &wgpu::Limits::default(),
            tree,
            expected_roots,
            old_capacity,
            old_capacity + 4096,
            1024,
            old_capacity + 4096,
        )
        .unwrap();
        assert_eq!(plan.capacity_bytes, old_capacity);
        assert_eq!(plan.visibility_capacity_bytes, old_capacity + 4096);
        assert_eq!(plan.staging_bytes, 0);
        assert_eq!(plan.stats_offset, 1024);
        assert_eq!(plan.tree.permutation, permutation);
        assert_eq!(plan.tree.roots, roots);
        assert_eq!(plan.build_cpu_ns(), plan.tree.build_cpu_ns);
    }
}

#[test]
fn spatial_rebuild_cpu_rejections_leave_next_valid_plan_available_without_gpu_creation() {
    let size = tree(257).gpu_bytes();
    let roots = tree(257).roots.len() as u32;
    let budget = size + 4096;
    let limits = wgpu::Limits::default();
    assert!(matches!(
        SpatialRebuildPlan::new(&limits, tree(257), roots, size, budget, 1024, budget - 1),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "重排空间可见性容量",
            ..
        })
    ));
    let low = wgpu::Limits {
        max_storage_buffer_binding_size: size - 1,
        ..limits.clone()
    };
    assert!(matches!(
        SpatialRebuildPlan::new(&low, tree(257), roots, size, budget, 1024, budget),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "重排空间节点/排列",
            ..
        })
    ));
    let valid =
        SpatialRebuildPlan::new(&limits, tree(257), roots, size, budget, 1024, budget).unwrap();
    assert_eq!(valid.capacity_bytes, size);
    assert_eq!(valid.visibility_capacity_bytes, budget);
    assert_eq!(valid.staging_bytes, 0);
}

#[test]
fn spatial_rebuild_cpu_capacity_arithmetic_is_checked_before_create() {
    let size = tree(1).gpu_bytes();
    for (old, scene) in [(size + 1, size), (0, u64::MAX)] {
        assert!(matches!(
            SpatialRebuildPlan::new(
                &wgpu::Limits::default(),
                tree(1),
                1,
                old,
                scene,
                0,
                u64::MAX
            ),
            Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "重排空间可见性容量算术",
                ..
            })
        ));
    }
}

#[test]
#[should_panic(expected = "兼容更新必须保持原绘制目录容量")]
fn spatial_rebuild_cpu_plan_rejects_root_count_change_before_gpu_creation() {
    let tree = tree(257);
    let size = tree.gpu_bytes();
    let _ = SpatialRebuildPlan::new(
        &wgpu::Limits::default(),
        tree,
        1,
        size,
        size + 4096,
        0,
        u64::MAX,
    );
}
