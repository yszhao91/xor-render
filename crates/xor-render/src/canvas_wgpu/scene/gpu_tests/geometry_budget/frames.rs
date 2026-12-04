//! 纯读旧宿主完成前缀之后仍收费；拒绝不能更新资产、几何句柄或脏状态。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：共享VB/IB旧host最后owner、整批早拒绝及释放后fresh图像"]
fn geometry_growth_keeps_old_host_versions_charged_and_rejects_before_asset_commit() {
    let (device, queue) = device(false);
    let first_bytes = capacities(&device, 1);
    let second_bytes = capacities(&device, 2);
    let third_bytes = capacities(&device, 4);
    assert_eq!(second_bytes, first_bytes * 2);
    assert_eq!(third_bytes, second_bytes * 2);
    let limit = second_bytes + third_bytes;
    let mut renderer = renderer(&device, 1, limit);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    assert_eq!(actual_capacity(&renderer), first_bytes);
    // 第二个旧版本帧没有几何Copy，真实纯读owner必须单独进入command完成guard。
    let held = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(renderer.diagnostics().uploaded_vertex_bytes, 0);
    assert_eq!(renderer.diagnostics().uploaded_index_bytes, 0);
    let held_command = held.encoder.finish();
    let (scene, second_assets) = fixture(2);
    renderer.set_assets(&second_assets);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare("geometry-second", &actual, &fresh(&device, &queue, 2));
    settle(&mut renderer, &device);
    let budget = renderer.scene.geometry_pages.budget().clone();
    assert_eq!(actual_capacity(&renderer), second_bytes);
    assert_eq!(budget.used_bytes(), first_bytes + second_bytes);
    let (_, third_assets) = fixture(4);
    renderer.set_assets(&third_assets);
    renderer.set_scene(&scene);
    let geometry = page_snapshot(&renderer);
    let geometry_ids = lease_ids(&renderer);
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
    );
    let revision = renderer.scene.asset_meshes["curved"].revision;
    let diagnostics = renderer.diagnostics().clone();
    for _ in 0..2 {
        assert!(matches!(encode(&mut renderer, &device, &queue, [64, 64]),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "场景共享几何Buffer", requested_bytes, reserved_bytes, max_bytes,
            }) if requested_bytes == third_bytes && reserved_bytes == first_bytes + second_bytes && max_bytes == limit));
        assert!(same_geometry(&renderer, &geometry));
        assert_eq!(lease_ids(&renderer), geometry_ids);
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            dirty
        );
        assert_eq!(renderer.scene.asset_meshes["curved"].revision, revision);
        assert_eq!(renderer.diagnostics(), &diagnostics);
        assert_eq!(budget.used_bytes(), first_bytes + second_bytes);
    }
    drop(geometry);
    drop(held_command);
    drop((held.hdr, held.output));
    assert_eq!(budget.used_bytes(), second_bytes);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare("geometry-third-retry", &actual, &fresh(&device, &queue, 4));
    settle(&mut renderer, &device);
    assert_eq!(budget.used_bytes(), third_bytes);
    assert_eq!(
        renderer
            .diagnostics()
            .geometry_buffer_memory
            .current_capacity_bytes,
        third_bytes
    );
}

#[test]
#[ignore = "真实GPU：几何预算低于实际8B种子时完整/空视口第一帧保持低额度并早拒绝"]
fn tiny_geometry_budget_rejects_without_changing_initial_gpu_handles() {
    let (device, queue) = device(false);
    for requests in [true, false] {
        let mut renderer = renderer(&device, 1, 7);
        let handles = page_snapshot(&renderer);
        let views = requests.then(|| super::super::target_budget::support::request([64, 64]));
        assert!(matches!(
            encode_requests(
                &mut renderer,
                &device,
                &queue,
                [64, 64],
                [64, 64],
                views.as_slice()
            ),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "场景共享几何Buffer",
                max_bytes: 7,
                ..
            })
        ));
        assert!(same_geometry(&renderer, &handles));
        assert_eq!(renderer.scene.geometry_pages.budget().used_bytes(), 8);
        assert_eq!(renderer.scene.geometry_pages.budget().limit_bytes(), 7);
        assert!(renderer.assets_dirty && renderer.scene_dirty);
        assert!(renderer.scene.materials.is_none());
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
    }
}
