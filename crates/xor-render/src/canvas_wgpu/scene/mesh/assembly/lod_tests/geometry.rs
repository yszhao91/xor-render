use super::*;

#[test]
fn all_levels_share_physical_geometry_without_duplicating_source_rows() {
    let scene = scene(2);
    let assets = assets();
    let lods = resolve(&assets, &chain());
    let mesh = build(
        &scene,
        &assets,
        &lods,
        true,
        CanvasGizmoMode::Hidden,
        u64::MAX,
    )
    .unwrap();
    let base = build(
        &scene,
        &assets,
        &lods,
        false,
        CanvasGizmoMode::Hidden,
        u64::MAX,
    )
    .unwrap();
    assert_eq!(mesh.vertices.len(), 6);
    assert_eq!(mesh.indices.len(), 36);
    assert_eq!(mesh.instances, base.instances);
    assert_eq!(mesh.instance_objects, base.instance_objects);
    assert_eq!(mesh.instance_materials, base.instance_materials);
    assert_eq!(mesh.material_parameters, base.material_parameters);
    assert_eq!(mesh.instances.len(), 4);
    assert_eq!(mesh.batches.len(), 2);
    assert_eq!(mesh.lod.sources.len(), 4);
    assert_eq!(mesh.lod.bins.len(), 4);
    assert_eq!(
        mesh.lod
            .errors
            .iter()
            .map(|e| e.value[0])
            .collect::<Vec<_>>(),
        [0.0, 0.125]
    );
    for (batch, bins) in mesh
        .batches
        .iter()
        .zip(mesh.lod.geometry.as_chunks::<2>().0)
    {
        assert_eq!(bins[0].sources, batch.instances);
        assert_eq!(bins[1].sources, batch.instances);
        assert_eq!(bins[0].indices, batch.indices);
        assert_eq!(bins[0].edges, batch.edge_indices);
        assert_eq!(bins[1].indices.start, batch.indices.start + 18);
    }
    assert_eq!(base.vertices.len(), 3);
    assert_eq!(base.indices.len(), 18);
    assert!(base.lod.sources.is_empty() && base.lod.errors.is_empty() && base.lod.bins.is_empty());
}

#[test]
fn level_used_as_another_base_is_not_appended_twice() {
    let mut scene = scene(2);
    scene.objects[1].mesh_asset = Some("low".into());
    let assets = assets();
    let lods = resolve(&assets, &chain());
    let mesh = build(
        &scene,
        &assets,
        &lods,
        true,
        CanvasGizmoMode::Hidden,
        u64::MAX,
    )
    .unwrap();
    assert_eq!(mesh.vertices.len(), 6);
    assert_eq!(mesh.indices.len(), 36);
    assert_eq!(mesh.instances.len(), 4);
    assert_eq!(mesh.batches.len(), 4);
    assert_eq!(mesh.lod.bins.len(), 6);
    assert_eq!(mesh.lod.geometry[1].indices, mesh.batches[2].indices);
    assert_eq!(mesh.lod.geometry[3].indices, mesh.batches[3].indices);
    assert_eq!(mesh.lod.bins[1].geometry, mesh.base_bins[2].geometry);
    assert_eq!(mesh.lod.bins[3].geometry, mesh.base_bins[3].geometry);
}

#[test]
fn missing_or_stale_level_recomputes_current_base_capacity() {
    let scene = scene(1);
    for missing in [false, true] {
        let mut assets = assets();
        if missing {
            assets.remove("low");
        } else {
            assets.get_mut("low").unwrap().revision = 2;
        }
        let lods = resolve(&assets, &chain());
        // 当前单三角VB=3×72=216B，IB=18×4=72B；页限额逐Buffer而非聚合。
        let mesh = build(&scene, &assets, &lods, true, CanvasGizmoMode::Hidden, 216).unwrap();
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(mesh.indices.len(), 18);
        assert!(mesh.lod.sources.iter().all(|s| s.levels[1..3] == [1, 0]));
    }
}

#[test]
fn paged_geometry_uses_device_limit_per_page_including_extra_levels_and_unique_edges() {
    let scene = scene(1);
    let assets = assets();
    let lods = resolve(&assets, &chain());
    assert!(build(&scene, &assets, &lods, true, CanvasGizmoMode::Hidden, 383).is_ok());
    assert!(build(&scene, &assets, &lods, true, CanvasGizmoMode::Hidden, 384).is_ok());
    assert!(build(&scene, &assets, &lods, false, CanvasGizmoMode::Hidden, 191).is_err());
}
