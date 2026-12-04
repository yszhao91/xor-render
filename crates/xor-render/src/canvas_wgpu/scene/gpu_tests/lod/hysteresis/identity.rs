//! 真实交互元数据与资产目录替换；history不能阻止强制base或继承旧目录。
use super::*;

fn interaction(renderer: &mut WgpuCanvasRenderer, hovered: bool, selected: bool) {
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&crate::canvas_scene::CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![crate::canvas_scene::CanvasInstanceUpdate {
                object_id: "near".into(),
                hovered: Some(hovered),
                selected: Some(selected),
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
}

#[test]
#[ignore = "真实GPU：Sparse hover/selected即时base清history与目录替换冷启动，原身份表实际配对观察"]
fn public_lod_gpu_hysteresis_interaction_and_new_catalog_invalidate_history() {
    let (device, queue) = device(false);
    let mut assets = fixture::assets();
    let requests = [support::view("persistent", 0)];
    let mut renderer = fixture::renderer(&device, &support::scene(5.0), &assets, support::config());
    for (iteration, hovered, selected) in [(0, true, false), (1, false, true)] {
        support::verify(
            &mut renderer,
            &device,
            &queue,
            &support::scene(5.0),
            &requests,
            &[1],
            &format!("lod-history-interaction-{iteration}-prime"),
        );
        interaction(&mut renderer, hovered, selected);
        let mut scene = support::scene(4.0);
        scene.objects[0].hovered = hovered;
        scene.objects[0].selected = selected;
        let state = support::verify(
            &mut renderer,
            &device,
            &queue,
            &scene,
            &requests,
            &[0],
            &format!("lod-history-interaction-{iteration}-forced"),
        );
        assert!(support::history_row(&state, 0)
            .iter()
            .all(|word| *word == 0));
        interaction(&mut renderer, false, false);
        support::verify(
            &mut renderer,
            &device,
            &queue,
            &support::scene(4.0),
            &requests,
            &[0],
            &format!("lod-history-interaction-{iteration}-released-cold"),
        );
    }
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(5.0),
        &requests,
        &[1],
        "lod-history-new-catalog-prime",
    );
    let old = renderer.scene.lod.as_ref().unwrap().test_history().clone();
    renderer.set_scene(&support::scene(4.0));
    let late_host = capture::encode(&mut renderer, &device, &queue, &requests).unwrap();
    assets.mesh_lods[0].revision = 2;
    renderer.set_assets(&assets);
    let current = support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &requests,
        &[0],
        "lod-history-new-catalog-cold",
    );
    assert_ne!(renderer.scene.lod.as_ref().unwrap().test_history(), &old);
    let late = late_host.submit(&device, &queue);
    capture::save("lod-history-old-catalog-late-host", &late);
    let after_late = support::state(
        &renderer,
        &device,
        &queue,
        "lod-history-new-catalog-after-old-host",
    );
    assert_eq!(after_late.history, current.history);
}
