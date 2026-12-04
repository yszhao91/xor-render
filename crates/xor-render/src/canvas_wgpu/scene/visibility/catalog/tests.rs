//! 无Device的实际CPU计划测试：目录字节、固定参数计费、拒绝恢复及设备布局限额。
use super::{layout::VisibilityLayout, plan::VisibilityMeshPlan};
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        MAX_VIEWPORTS,
        bounds::SceneBounds,
        mesh::{PrimitiveMeshes, SceneMesh, build_scene},
    },
};
use crate::production::CompiledMaterialLibrary;
use std::collections::HashMap;

pub(super) fn fixture(count: usize) -> (SceneBounds, SceneMesh) {
    let snapshot = CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                CanvasSceneObject::new(
                    format!("part-{i}"),
                    if i % 2 == 0 {
                        CanvasSceneShape::Cube
                    } else {
                        CanvasSceneShape::Plane
                    },
                )
            })
            .collect(),
        ..Default::default()
    };
    let primitives = PrimitiveMeshes::new();
    let bounds = SceneBounds::build(&snapshot, &primitives, &HashMap::new()).unwrap();
    let mesh = build_scene(
        &snapshot,
        CanvasGizmoMode::Hidden,
        &primitives,
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    (bounds, mesh)
}

fn plan(
    bounds: &SceneBounds,
    mesh: &SceneMesh,
    budget: u64,
    spatial: bool,
) -> Result<VisibilityMeshPlan, CanvasRenderError> {
    VisibilityMeshPlan::new(&wgpu::Limits::default(), mesh, bounds, 256, budget, spatial)
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_ne_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[test]
fn cpu_visibility_plan_preserves_catalog_bases_scan_and_fixed_params_capacity() {
    for count in [0, 1, 65, 257] {
        let (bounds, mesh) = fixture(count);
        let plan = plan(&bounds, &mesh, u64::MAX, false).unwrap();
        let bins = mesh.base_bins.len() as u64;
        let views = MAX_VIEWPORTS as u64;
        let mut items = count;
        let mut scan_words = 0;
        while items > 0 {
            scan_words += items;
            if items <= 64 {
                break;
            }
            items = items.div_ceil(64);
        }
        let expected = (count as u64 * views * 4).max(4)
            + (bins * views * 40).max(40)
            + (bins * 32).max(32)
            + bins.max(1) * views * 256
            + views * 256
            + (scan_words as u64 * 4).max(4)
            + 6 * 256;
        assert_eq!(plan.capacity_bytes, expected);
        assert_eq!(plan.staging_bytes, 0);
        assert!(plan.tree.is_none());
        assert_eq!(plan.catalog.len(), mesh.base_bins.len().max(1));
        if count == 0 {
            assert_eq!(plan.catalog, [[0; 8]]);
            assert!(plan.bases.iter().all(|byte| *byte == 0));
        }
        for (bin, row) in mesh.base_bins.iter().enumerate() {
            let batch = &mesh.batches[row.base_batch as usize];
            assert_eq!(
                plan.catalog[bin],
                [
                    batch.instances.start,
                    batch.instances.end,
                    row.geometry.triangles.start,
                    row.geometry.triangles.end - row.geometry.triangles.start,
                    row.geometry.edges.start,
                    row.geometry.edges.end - row.geometry.edges.start,
                    0,
                    0,
                ]
            );
            for view in 0..MAX_VIEWPORTS {
                let offset = (view * mesh.base_bins.len() + bin) * 256;
                assert_eq!(
                    word(&plan.bases, offset),
                    view as u32 * count as u32 + batch.instances.start
                );
                assert!(plan.bases[offset + 4..offset + 256].iter().all(|b| *b == 0));
            }
        }
        for level in 0..6 {
            assert_eq!(word(&plan.stages, level * 256), level as u32);
            assert!(
                plan.stages[level * 256 + 4..(level + 1) * 256]
                    .iter()
                    .all(|b| *b == 0)
            );
        }
    }
}

#[test]
fn cpu_visibility_plan_rejects_one_byte_short_without_changing_later_valid_plan() {
    let (bounds, mesh) = fixture(257);
    for spatial in [false, true] {
        let valid = plan(&bounds, &mesh, u64::MAX, spatial).unwrap();
        assert!(matches!(
            plan(&bounds, &mesh, valid.capacity_bytes - 1, spatial),
            Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "GPU 可见性容量预算",
                ..
            })
        ));
        let recovered = plan(&bounds, &mesh, valid.capacity_bytes, spatial).unwrap();
        assert_eq!(recovered.capacity_bytes, valid.capacity_bytes);
        assert_eq!(recovered.catalog, valid.catalog);
        assert_eq!(recovered.bases, valid.bases);
        assert_eq!(recovered.stages, valid.stages);
        assert_eq!(recovered.staging_bytes, 0);
    }
}

#[test]
fn cpu_visibility_plan_adds_tree_and_stats_once_without_changing_draw_bytes() {
    let (bounds, mesh) = fixture(1025);
    let linear = plan(&bounds, &mesh, u64::MAX, false).unwrap();
    let spatial = plan(&bounds, &mesh, u64::MAX, true).unwrap();
    let tree = spatial.tree.as_ref().unwrap();
    assert_eq!(
        spatial.capacity_bytes,
        linear.capacity_bytes + tree.gpu_bytes() + tree.stats_bytes()
    );
    assert_eq!(spatial.layout.scan.levels, linear.layout.scan.levels);
    assert_eq!(spatial.catalog, linear.catalog);
    assert_eq!(spatial.bases, linear.bases);
    assert_eq!(spatial.stages, linear.stages);
}

#[test]
fn cpu_visibility_layout_rejects_virtual_integer_dispatch_and_binding_overloads_without_device() {
    let limits = wgpu::Limits::default();
    for (candidates, bins, stride) in [
        (u64::MAX, 1, 256),
        (u64::from(u32::MAX) / MAX_VIEWPORTS as u64 + 1, 1, 256),
        (1, u64::from(u32::MAX) + 1, 256),
        (1, 1, u64::MAX - 255),
        (1, 1, 16),
        (1, 1, 257),
    ] {
        assert!(VisibilityLayout::new(&limits, candidates, bins, stride).is_err());
    }
    let storage = wgpu::Limits {
        max_storage_buffer_binding_size: 255,
        ..limits.clone()
    };
    assert!(VisibilityLayout::new(&storage, 4, 1, 256).is_err());
    let dispatch = wgpu::Limits {
        max_compute_workgroups_per_dimension: 1,
        ..limits.clone()
    };
    assert!(VisibilityLayout::new(&dispatch, 65, 1, 256).is_err());
    assert!(VisibilityLayout::new(&dispatch, 64, 1, 256).is_ok());
    let uniform = wgpu::Limits {
        max_uniform_buffer_binding_size: 175,
        ..limits
    };
    assert!(VisibilityLayout::new(&uniform, 1, 1, 256).is_err());
}

#[test]
fn cpu_visibility_plan_rejects_invalid_or_overlapping_source_ranges_before_tree_and_creation() {
    let (bounds, mut mesh) = fixture(5);
    mesh.batches[0].instances.end = 6;
    assert!(matches!(
        plan(&bounds, &mesh, u64::MAX, true),
        Err(CanvasRenderError::InvalidSceneInstance { .. })
    ));
    let (bounds, mut mesh) = fixture(5);
    mesh.batches[1].instances.start = mesh.batches[0].instances.end - 1;
    assert!(matches!(
        plan(&bounds, &mesh, u64::MAX, true),
        Err(CanvasRenderError::InvalidSceneInstance { .. })
    ));
}
