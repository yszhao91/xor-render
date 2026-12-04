//! 实际未提交CS、NoRender Copy回放、全取消重建及wholeframe容量拒绝。
use super::*;

#[test]
#[ignore = "真实GPU：未提交选层/NoRender回放不推进history，全取消恢复用新零历史"]
fn public_lod_gpu_hysteresis_canceled_encoder_and_no_render_do_not_advance() {
    let (device, queue) = device(false);
    let requests = [support::view("persistent", 0)];
    let assets = fixture::assets();
    let mut renderer = fixture::renderer(&device, &support::scene(4.0), &assets, support::config());
    let initial = support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &requests,
        &[0],
        "lod-history-cancel-initial",
    );
    renderer.set_scene(&support::scene(5.0));
    let held = capture::encode(&mut renderer, &device, &queue, &requests).unwrap();
    let unsubmitted = support::state(&renderer, &device, &queue, "lod-history-unsubmitted");
    assert_eq!(unsubmitted.history, initial.history);
    let empty = capture::encode(&mut renderer, &device, &queue, &[]).unwrap();
    empty.submit(&device, &queue); // 实际提交上传回放，不能凭上传marker认定Select已执行。
    let no_render = support::state(&renderer, &device, &queue, "lod-history-no-render-replay");
    assert_eq!(no_render.history, initial.history);
    assert!(no_render.facts.active.iter().all(|active| !*active));
    drop(held);
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &requests,
        &[0],
        "lod-history-after-no-render-cold",
    );

    renderer.set_scene(&support::scene(5.0));
    let canceled = capture::encode(&mut renderer, &device, &queue, &requests).unwrap();
    let previous_history = renderer.scene.lod.as_ref().unwrap().test_history().clone();
    drop(canceled);
    capture::encode(&mut renderer, &device, &queue, &[])
        .unwrap()
        .submit(&device, &queue);
    let recovered = support::state(
        &renderer,
        &device,
        &queue,
        "lod-history-authoritative-no-render",
    );
    assert_ne!(
        renderer.scene.lod.as_ref().unwrap().test_history(),
        &previous_history
    );
    assert!(recovered.history.iter().all(|word| *word == 0));
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &requests,
        &[0],
        "lod-history-authoritative-next-actual",
    );
}

#[test]
#[ignore = "真实GPU：少1B旧目录拒绝不污染历史/Params/token，合法额度重试保留粗层"]
fn public_lod_gpu_hysteresis_budget_rejection_is_atomic() {
    let (device, queue) = device(false);
    let requests = [support::view("persistent", 0)];
    let assets = fixture::assets();
    let mut renderer = fixture::renderer(&device, &support::scene(5.0), &assets, support::config());
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(5.0),
        &requests,
        &[1],
        "lod-history-budget-prime",
    );
    let before = support::state(&renderer, &device, &queue, "lod-history-before-rejection");
    let lod = renderer.scene.lod.as_ref().unwrap();
    let handle = lod.test_history().clone();
    let full_budget = renderer.scene.config.mesh_lod_budget_bytes;
    renderer.scene.config.mesh_lod_budget_bytes = lod.capacity_bytes - 1;
    renderer.set_scene(&support::scene(4.0));
    let failure = capture::encode(&mut renderer, &device, &queue, &requests).err();
    let after = support::state(&renderer, &device, &queue, "lod-history-after-rejection");
    super::super::super::image::save(
        "lod-history-rejection-result",
        "json",
        serde_json::to_string_pretty(&serde_json::json!({"failure":format!("{failure:?}")}))
            .unwrap()
            .as_bytes(),
    );
    assert!(matches!(
        failure,
        Some(CanvasRenderError::SceneBufferCapacityExceeded { .. })
    ));
    assert_eq!(renderer.scene.lod.as_ref().unwrap().test_history(), &handle);
    assert_eq!(after.history, before.history);
    assert_eq!(after.params, before.params);
    renderer.scene.config.mesh_lod_budget_bytes = full_budget;
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &requests,
        &[1],
        "lod-history-budget-retry-same-view",
    );
}
