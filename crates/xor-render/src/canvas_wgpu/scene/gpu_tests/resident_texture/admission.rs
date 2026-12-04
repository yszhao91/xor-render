//! 正常资产/对象联合暂存拒绝；已取得resident预留必须全部退款，旧生产资源不变。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：resident与texture staging单独可准入，对象joint staging拒绝全部退款且fresh重试"]
fn joint_object_staging_refusal_refunds_entire_resident_reservation() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let a = fixtures::assets([180, 30, 20, 255], 1, [37, 19], false);
    let mut b = fixtures::assets([30, 20, 180, 255], 2, [37, 19], false);
    b.meshes[0].revision = 2;
    let mut cfg = config(1024 * 1024);
    cfg.upload_staging_budget_bytes = 128 * 1024;
    cfg.max_pending_upload_frames = 2;
    let mut renderer = configured(&device, &scene, &a, cfg);
    let original = draw(&mut renderer, &device, &queue);
    compare(
        "resident-joint-original",
        &original,
        &scene,
        &a,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    let held = encode(&mut renderer, &device, &queue).unwrap();
    let mut expanded = scene.clone();
    for index in 1..1001 {
        let mut object = scene.objects[0].clone();
        object.id = format!("resident-joint-{index}");
        expanded.objects.push(object);
    }
    renderer.set_scene(&expanded);
    renderer.set_assets(&b);
    let before = state::HeldState::capture(&renderer);
    let baseline_live = renderer.scene.resident_texture_budget.used_bytes();
    let max_chunk = {
        let uploads = renderer.upload_pool.begin(&device).unwrap();
        assert_eq!(uploads.reserved(), 65536);
        uploads.max_chunk_bytes()
    };
    let texture_plan = renderer
        .scene
        .plan_asset_upload(&b, &device, max_chunk)
        .unwrap();
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        baseline_live + 2812
    );
    assert!(
        texture_plan.staging_bytes() + crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE < 65536
    );
    let objects = renderer
        .scene
        .plan_asset_scene_resources(&device, &expanded, renderer.gizmo_mode, &texture_plan)
        .unwrap();
    assert!(
        objects.staging_bytes
            + texture_plan.staging_bytes()
            + crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE
            > 65536
    );
    drop((objects, texture_plan));
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        baseline_live
    );
    let transfers = renderer.upload_pool.test_pending_transfer_count();
    let error = rejection(&mut renderer, &device, &queue);
    assert!(
        matches!(
            error,
            CanvasRenderError::UploadBudgetExceeded {
                max_bytes: 131072,
                ..
            }
        ),
        "必须走联合prepare而非resident拒绝: {error:?}"
    );
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        baseline_live,
        "AssetUploadPlan的完整预留必须退款"
    );
    before.assert_unchanged(&renderer);
    assert_eq!(
        renderer.upload_pool.test_pending_transfer_count(),
        transfers
    );
    assert!(renderer.assets_dirty);
    renderer.set_scene(&scene);
    let retried = encode(&mut renderer, &device, &queue).unwrap();
    frame::compare(
        "resident-joint-held-red",
        &held.submit(&device, &queue),
        &original,
    );
    let actual = retried.submit(&device, &queue);
    compare(
        "resident-joint-retry-blue",
        &actual,
        &scene,
        &b,
        &device,
        &queue,
    );
    assert_ne!(actual.hdr, original.hdr);
    assert_eq!(renderer.scene.asset_meshes["curved"].revision, 2);
    drop(before);
    settle(&mut renderer, &device);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 2812
    );
    raw::assert_asset(
        &owner(&renderer, "paint"),
        &b.textures[0],
        &device,
        &queue,
        "resident-joint-blue",
    );
}
