//! 多WG/multi-bin atomic真实输出：仅比较集合与计数，不能依赖追加次序。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实GPU：actual Device maxGroups2，193候选四bin/129同bin跨组atomic重复完整set"]
fn actual_low_limit_two_axis_atomic_selection_preserves_every_unique_source() {
    let requested = wgpu::Limits {
        max_compute_workgroups_per_dimension: 2,
        ..Default::default()
    };
    let (device, queue) = device_with_limits(false, Some(requested));
    let extent = [64, 64];
    let views = fixture::views(extent);
    let snapshot = fixture::cubes(193);
    let renderer = preparation::prepare(
        &device,
        &queue,
        &snapshot,
        &Default::default(),
        extent,
        &views,
        CanvasGizmoMode::Hidden,
    );
    let mut state = encoding::producer(&device, &renderer, extent, &views);
    let mut pool = FrameUploadPool::new(&device, 65536, 16);
    for repeat in 0..4 {
        let encoded = encoding::record(
            &device, &renderer, &mut state, &mut pool, extent, &views, true,
        );
        let result = capture::capture(&device, &queue, &renderer, &state, encoded, extent);
        let rejected = BTreeSet::new();
        evidence::save(
            &format!("atomic2-{repeat}"),
            &device,
            &renderer,
            &snapshot,
            &views,
            &result,
            &rejected,
            "requested maxGroups=2; 193 candidates, 129 in one bin; atomic order unrestricted",
        );
        assert_eq!(device.limits().max_compute_workgroups_per_dimension, 2);
        assert!(renderer.scene.pipelines.storage_instances);
        let raw = result.catalog.as_ref().unwrap();
        assert_eq!(raw[0].len() / 2, 193);
        assert_eq!(raw[1].len() / 8, 4);
        assert!(raw[1].as_chunks::<8>().0.iter().any(|b| b[1] >= 129));
        let variants: BTreeSet<_> = raw[1]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| (b[5], b[6]))
            .collect();
        assert_eq!(variants, BTreeSet::from([(0, 0), (0, 1), (1, 0), (1, 1)]));
        assert_eq!(result.work.selection, 2);
        oracle::selection(&result, &renderer, &snapshot, &rejected);
        oracle::views(&result, &views, true);
    }
}

#[test]
#[ignore = "真实GPU：真实Mask和Gizmo来源被排除，合法selected/hovered保留公共superset"]
fn public_mask_gizmo_are_excluded_but_interaction_remains_in_gpu_selected_set() {
    let (device, queue) = device(false);
    let extent = [64, 64];
    let views = fixture::views(extent);
    let mut snapshot = fixture::cubes(133);
    snapshot.objects[0].selected = true;
    snapshot.objects[1].hovered = true;
    snapshot.objects[131].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    snapshot.objects[132].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    let mut renderer = preparation::prepare(
        &device,
        &queue,
        &snapshot,
        &Default::default(),
        extent,
        &views,
        CanvasGizmoMode::Move,
    );
    // 原公共入口生成的真实Gizmo可能超过96indices；只截取其首个真实三角形隔离None归属门禁。
    // VB/IB/Transform/metadata保持原生产资源，不造AABB，也不把该仪表称public Canvas变更事务。
    let mesh = &mut renderer.scene.mesh;
    let owners = &mesh.instance_objects;
    for (owner, batch) in mesh.batches.iter_mut().enumerate() {
        if batch.indices.end - batch.indices.start >= 3
            && batch
                .instances
                .clone()
                .all(|draw| owners[draw as usize].is_none())
        {
            batch.indices.end = batch.indices.start + 3;
            // 同步同版物理覆盖，仍借真实第一页的首个三角形，不改变GPU顶点/索引字节。
            let first = mesh.base_fragments[owner].start;
            mesh.base_fragments[owner] = first..first + 1;
            let geometry = &mut mesh.base_bins[first as usize].geometry;
            geometry.triangles.end = geometry.triangles.start + 3;
        }
    }
    let mut state = encoding::producer(&device, &renderer, extent, &views);
    let mut pool = FrameUploadPool::new(&device, 65536, 16);
    let encoded = encoding::record(
        &device, &renderer, &mut state, &mut pool, extent, &views, false,
    );
    let result = capture::capture(&device, &queue, &renderer, &state, encoded, extent);
    let rejected = BTreeSet::new();
    evidence::save(
        "mask-gizmo-interaction",
        &device,
        &renderer,
        &snapshot,
        &views,
        &result,
        &rejected,
        "Mask from public production input; actual Gizmo first real triangle subrange isolates None owner exclusion; raw geometry unchanged; no Blend rendering claim",
    );
    assert!(renderer
        .scene
        .mesh
        .instance_objects
        .iter()
        .any(Option::is_none));
    assert!(renderer.scene.mesh.batches.iter().any(|b| {
        b.indices.end - b.indices.start == 3
            && b.instances
                .clone()
                .all(|draw| renderer.scene.mesh.instance_objects[draw as usize].is_none())
    }));
    assert!(renderer
        .scene
        .mesh
        .batches
        .iter()
        .any(|b| b.material.surface.alpha_mode == RenderAlphaMode::Mask));
    assert_eq!(state.stats().seed_candidates, 131);
    oracle::selection(&result, &renderer, &snapshot, &rejected);
    oracle::views(&result, &views, false);
}
