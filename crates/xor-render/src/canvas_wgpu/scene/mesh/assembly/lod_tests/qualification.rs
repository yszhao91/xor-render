use super::*;

#[test]
fn storage_batch_keeps_per_source_unlit_eligibility() {
    let mut scene = scene(2);
    scene.objects[1].material.inline_surface.unlit = true;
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
    assert_eq!(mesh.batches.len(), 2);
    assert_eq!(
        mesh.lod
            .sources
            .iter()
            .map(|s| s.levels[2])
            .collect::<Vec<_>>(),
        [1, 0, 1, 0]
    );
    assert!(mesh.lod.sources.iter().all(|s| s.levels[0..2] == [0, 2]));
}

#[test]
fn masked_sources_keep_lod_while_blend_and_gizmo_stay_base() {
    let mut scene = scene(3);
    scene.objects[0].material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    scene.objects[1].material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
    scene.objects[2].selected = true;
    let assets = assets();
    let lods = resolve(&assets, &chain());
    let mesh = build(
        &scene,
        &assets,
        &lods,
        true,
        CanvasGizmoMode::Move,
        u64::MAX,
    )
    .unwrap();
    for (index, owner) in mesh.instance_objects.iter().enumerate() {
        let source = mesh.lod.sources[index];
        if matches!(owner.as_deref(), Some("building-0" | "building-2")) {
            assert_eq!(
                source.levels[2], 1,
                "Mask保真实LOD资格；选择由GPU metadata即时force-base"
            );
        } else {
            assert_eq!(source.levels[2], 0);
        }
        assert_eq!(source.local_min[3], 0.0);
        assert_eq!(source.local_max[3], 0.0);
    }
    assert_eq!(mesh.instances.len(), 7);
    assert_eq!(mesh.lod.sources.len(), 7);
    let gizmo = mesh.lod.sources.last().unwrap();
    assert_eq!(gizmo.levels, [0, 1, 0, 0]);
    let last = mesh.lod.bins.last().unwrap();
    assert_eq!(last.sources, 6..7);
    assert!(last.geometry.edges.is_empty());
    assert!(mesh.batches.last().unwrap().always_shaded);
}
