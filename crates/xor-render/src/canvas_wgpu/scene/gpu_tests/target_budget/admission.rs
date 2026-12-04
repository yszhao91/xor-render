//! 目标屏障必须在全取消恢复和资产/对象提交前拒绝；后期失败全退预留。
use super::super::asset_admission::{material_bindings, object_buffers, snapshot};
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：全取消后目标连拒保持权威资产/对象缓存与恢复请求，不产生伪pending日志"]
fn target_refusal_precedes_cancel_recovery_and_preserves_authoritative_requests() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let mut config = config(49164 + seed);
    config.max_pending_upload_frames = 2;
    let scene = super::super::texture_uploads::scene();
    let old_assets = super::super::texture_uploads::assets([180, 30, 20, 255], 1, [37, 19]);
    let new_assets = super::super::texture_uploads::assets([30, 20, 180, 255], 2, [37, 19]);
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(&old_assets);
    renderer.set_scene(&scene);
    let prior = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    drop(renderer.upload_pool.begin(&device).unwrap());
    drop(encode(&mut renderer, &device, &queue, [64, 64]).unwrap());
    let mut expanded = scene.clone();
    for index in 1..8 {
        let mut object = scene.objects[0].clone();
        object.id = format!("target-cancel-{index}");
        object.position = [index as f32 * 0.05, 0.0, -index as f32 * 0.05];
        expanded.objects.push(object);
    }
    renderer.set_assets(&new_assets);
    renderer.set_scene(&expanded);
    let before = snapshot(&renderer);
    let buffers = object_buffers(&renderer);
    let materials = material_bindings(&renderer);
    let targets = target_handles(&renderer);
    let bindings = target_bindings(&renderer);
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
    );
    let revision = renderer.scene_revision();
    let light_id = renderer.scene.local_lighting.table.lease.id();
    let identities = super::state::identities(&renderer);
    let cursor = renderer.source_cursor;
    let pending_instances = renderer.pending_instances.clone();
    let table_bytes = super::state::gpu_tables(&renderer, &device, &queue);
    let texture = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture("paint");
    for _ in 0..3 {
        assert!(matches!(
            encode(&mut renderer, &device, &queue, [80, 80]),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "生产帧附件",
                requested_bytes: 76800,
                reserved_bytes,
                max_bytes,
            }) if reserved_bytes == 49164 + seed && max_bytes == 49164 + seed
        ));
        assert_eq!(
            snapshot(&renderer),
            before,
            "拒绝发生在恢复之前，不得清空CPU/GPU镜像"
        );
        assert_eq!(object_buffers(&renderer), buffers);
        assert_eq!(material_bindings(&renderer), materials);
        assert_eq!(target_handles(&renderer), targets);
        assert_eq!(target_bindings(&renderer), bindings);
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            dirty
        );
        assert_eq!(renderer.scene_revision(), revision);
        assert_eq!(renderer.scene.local_lighting.table.lease.id(), light_id);
        assert_eq!(super::state::identities(&renderer), identities);
        assert_eq!(renderer.source_cursor, cursor);
        assert_eq!(renderer.pending_instances, pending_instances);
        assert_eq!(
            super::state::gpu_tables(&renderer, &device, &queue),
            table_bytes
        );
        assert_eq!(
            renderer
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_asset_texture("paint"),
            texture
        );
        assert_eq!(renderer.scene.target_budget.used_bytes(), 49164 + seed);
        let pending = renderer.upload_pool.begin(&device).unwrap();
        assert!(
            pending.scene_rebuild_required,
            "目标失败不能提前ack持久恢复请求"
        );
    }
    let max_chunk = renderer
        .upload_pool
        .begin(&device)
        .unwrap()
        .max_chunk_bytes();
    assert_eq!(
        renderer
            .scene
            .plan_asset_upload(&old_assets, &device, max_chunk)
            .unwrap()
            .staging_bytes(),
        0
    );
    assert!(
        renderer
            .scene
            .plan_asset_upload(&new_assets, &device, max_chunk)
            .unwrap()
            .staging_bytes()
            > 0
    );
    assert!(renderer.assets_dirty);
    drop((before, buffers, materials, targets, bindings, texture));
    // 回到旧尺寸仍消费保留的新资产请求；恢复结果需独立生产蓝纹理参考。
    renderer.set_scene(&scene);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare(
        "target-recovery-refused-retry",
        &actual,
        &fresh(&device, &queue, &scene, &new_assets, [64, 64]),
    );
    assert_ne!(actual.output, prior.output);
    assert!(!renderer.assets_dirty);
    assert!(
        !renderer
            .upload_pool
            .begin(&device)
            .unwrap()
            .scene_rebuild_required
    );
    super::probe::assert_black(&super::probe::black_bytes(&renderer, &device, &queue));
}

#[test]
#[ignore = "真实GPU：目标reserve可成功但纹理对象联合暂存拒绝，新目标未建且reservation完整退款"]
fn later_upload_refusal_refunds_target_reservation_and_preserves_old_bundle() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let scene = super::super::texture_uploads::scene();
    let old_assets = super::super::texture_uploads::assets([180, 30, 20, 255], 1, [37, 19]);
    let new_assets = super::super::texture_uploads::assets([30, 20, 180, 255], 2, [37, 19]);
    // 80尺寸只新增HDR/Depth；8B不可变Bloom bank复用，独立Shadow仍只计4B。
    let mut config = config(49164 + 76800 + seed);
    config.upload_staging_budget_bytes = 128 * 1024;
    config.max_pending_upload_frames = 2;
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(&old_assets);
    renderer.set_scene(&scene);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    drop(renderer.upload_pool.begin(&device).unwrap());
    let held = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let mut expanded = scene.clone();
    for index in 1..1001 {
        let mut object = scene.objects[0].clone();
        object.id = format!("target-upload-refusal-{index}");
        expanded.objects.push(object);
    }
    renderer.set_assets(&new_assets);
    renderer.set_scene(&expanded);
    let before = snapshot(&renderer);
    let handles = target_handles(&renderer);
    let bindings = target_bindings(&renderer);
    let buffers = object_buffers(&renderer);
    let identities = super::state::identities(&renderer);
    let table_bytes = super::state::gpu_tables(&renderer, &device, &queue);
    let texture = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture("paint");
    assert!(matches!(
        encode(&mut renderer, &device, &queue, [80, 80]),
        Err(CanvasRenderError::UploadBudgetExceeded {
            max_bytes: 131072,
            ..
        })
    ));
    assert_eq!(snapshot(&renderer), before);
    assert_eq!(target_handles(&renderer), handles);
    assert_eq!(target_bindings(&renderer), bindings);
    assert_eq!(object_buffers(&renderer), buffers);
    assert_eq!(super::state::identities(&renderer), identities);
    assert_eq!(
        super::state::gpu_tables(&renderer, &device, &queue),
        table_bytes
    );
    assert_eq!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_asset_texture("paint"),
        texture
    );
    assert_eq!(
        renderer.scene.target_budget.used_bytes(),
        49164 + seed,
        "未安装新80目标的全预留退款"
    );
    assert!(renderer.assets_dirty && renderer.scene_dirty);
    drop((before, handles, bindings, buffers, texture));
    // held还在时恢复小场景也可合法准入；两帧顺序提交后比较实际输出。
    renderer.set_scene(&scene);
    let retry = encode(&mut renderer, &device, &queue, [80, 80]).unwrap();
    held.submit(&device, &queue);
    let actual = retry.submit(&device, &queue);
    compare(
        "target-late-upload-refusal-retry",
        &actual,
        &fresh(&device, &queue, &scene, &new_assets, [80, 80]),
    );
}
