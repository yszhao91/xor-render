//! force-base必须实际进入选层/主图；缺层、旧修订和全取消恢复保留完整原几何。
use super::*;

#[test]
#[ignore = "真实GPU：LOD交互/unlit/缺层/stale以及取消→NoRender→恢复仍消费权威base"]
fn public_lod_force_base_and_cancelled_recovery_keep_authority() {
    let (device, queue) = device(false);
    let base = fixture::scene();
    let assets = fixture::assets();
    let request = fixture::views()[0].clone();
    let mut renderer = fixture::renderer(&device, &base, &assets, fixture::config());
    for (index, kind) in ["hover", "selected", "unlit", "missing", "stale"]
        .into_iter()
        .enumerate()
    {
        let mut scene = base.clone();
        let mut inputs = assets.clone();
        match kind {
            "hover" => {
                for object in &mut scene.objects {
                    object.hovered = true;
                }
            }
            "selected" => {
                for object in &mut scene.objects {
                    object.selected = true;
                }
            }
            "unlit" => scene.objects[1].material.inline_surface.unlit = true,
            "missing" => inputs.meshes.retain(|m| m.key != "coarse"),
            "stale" => inputs.mesh_lods[0].levels[0].revision = 2,
            _ => unreachable!(),
        }
        inputs.mesh_lods[0].revision = index as u64 + 2;
        renderer.set_assets(&inputs);
        renderer.set_scene(&scene);
        let actual = capture::draw(
            &mut renderer,
            &device,
            &queue,
            std::slice::from_ref(&request),
        );
        capture::save(&format!("lod-force-{kind}-before-gates"), &actual);
        let facts = capture::facts(&renderer, &device, &queue, &format!("lod-force-{kind}"));
        oracle::selection(&facts, 0, &[0, 0]);
        let mut config = fixture::config();
        config.gpu_mesh_lod = false;
        let mut reference = fixture::renderer(&device, &scene, &inputs, config);
        let expected = capture::draw(
            &mut reference,
            &device,
            &queue,
            std::slice::from_ref(&request),
        );
        capture::full_equal(&format!("lod-force-{kind}"), &actual, &expected);
    }
    let mut newest = base.clone();
    for object in &mut newest.objects {
        object.hovered = true;
    }
    let mut latest_assets = assets.clone();
    latest_assets.mesh_lods[0].revision = 20;
    renderer.set_assets(&latest_assets);
    renderer.set_scene(&newest);
    let cancelled = capture::encode(
        &mut renderer,
        &device,
        &queue,
        std::slice::from_ref(&request),
    )
    .unwrap();
    drop(cancelled); // 真实Guard取消；不能把encode当作GPU选层完成。
    let empty = capture::encode(&mut renderer, &device, &queue, &[]).unwrap();
    assert!(renderer
        .scene
        .lod_active_views
        .iter()
        .all(|active| !*active));
    empty.submit(&device, &queue);
    let actual = capture::draw(
        &mut renderer,
        &device,
        &queue,
        std::slice::from_ref(&request),
    );
    capture::save("lod-cancel-recovery-before-gates", &actual);
    let facts = capture::facts(&renderer, &device, &queue, "lod-cancel-recovery");
    oracle::selection(&facts, 0, &[0, 0]);
    let mut config = fixture::config();
    config.gpu_mesh_lod = false;
    let mut reference = fixture::renderer(&device, &newest, &latest_assets, config);
    let expected = capture::draw(&mut reference, &device, &queue, &[request]);
    capture::full_equal("lod-cancel-recovery", &actual, &expected);

    // 混色边线的原全局有序合同优先；实际Delta后不能读取旧selected行冒充本帧LOD工作。
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&crate::canvas_scene::CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![crate::canvas_scene::CanvasInstanceUpdate {
                object_id: "near".into(),
                hovered: Some(false),
                selected: None,
                position: None,
                rotation_degrees: None,
                scale: None,
                material_surface: None,
                layers: None,
                lighting_layers: None,
                shadow_caster_policy: None,
            }],
        })
        .unwrap();
    newest.objects[0].hovered = false;
    let request = fixture::views()[0].clone();
    let actual = capture::draw(
        &mut renderer,
        &device,
        &queue,
        std::slice::from_ref(&request),
    );
    assert!(renderer
        .scene
        .lod_active_views
        .iter()
        .all(|active| !*active));
    let mut reference = fixture::renderer(&device, &newest, &latest_assets, config);
    let expected = capture::draw(&mut reference, &device, &queue, &[request]);
    capture::full_equal("lod-mixed-tone-delta-base", &actual, &expected);
}
