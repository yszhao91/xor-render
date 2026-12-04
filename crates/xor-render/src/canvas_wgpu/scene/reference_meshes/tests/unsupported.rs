//! 合法动画或风形变仍明确拒绝静态参考，不能静默漏掉可见前景。
use super::*;

#[test]
fn valid_dynamic_mesh_and_wind_do_not_claim_static_front_surface_coverage() {
    let mut sources = sources(1);
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object("tile")],
        ..Default::default()
    };
    let static_index = prepare(&scene, &sources, u64::MAX, None).unwrap();
    scene.objects[0].wind = Some(Default::default());
    let hit = front_surface_target_with_reference(
        camera(50.),
        &scene,
        [0.5, 0.5],
        1.,
        None,
        true,
        Some(query(&static_index, &sources)),
    )
    .0;
    assert!(hit.pointer_surface_blocked_reason.is_some());
    scene.objects[0].wind = None;
    let identity = [
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ];
    let source = sources.get_mut("mesh").unwrap();
    source.animation = Some(Arc::new(crate::production::RenderMeshAnimation {
        source: Arc::new(xor_asset::ModelDynamicScene {
            import_scale: 1.,
            nodes: vec![xor_asset::ModelDynamicNode {
                source_index: 0,
                parent: None,
                local: xor_asset::ModelNodeTransform::Matrix(identity),
                morph_weights: vec![],
            }],
            skins: vec![],
            clips: vec![],
        }),
        primitives: vec![crate::production::RenderPrimitiveAnimation {
            vertex_start: 0,
            vertex_count: 3,
            node: 0,
            skin: None,
            morph_targets: vec![],
        }],
    }));
    source.validate().unwrap();
    let dynamic = prepare(&scene, &sources, u64::MAX, None).unwrap();
    assert_eq!(dynamic.entries.len(), 0);
    for indices in [&static_index, &dynamic] {
        let hit = front_surface_target_with_reference(
            camera(50.),
            &scene,
            [0.5, 0.5],
            1.,
            None,
            true,
            Some(query(indices, &sources)),
        )
        .0;
        assert!(hit.pointer_surface_blocked_reason.is_some());
        assert!(hit.picked_world_position.is_none());
    }
}
