//! 实际附件纯读的零传输、跨域去重与最后命令/日志读者退款。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：纯FS读取生产附件不上传，真实lease去重并在最后提交/取消读者后退款"]
fn pure_sampling_retains_real_targets_without_transfers_and_refunds_last_owner() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let scene = super::super::texture_uploads::scene();
    let assets = super::super::texture_uploads::assets([180, 30, 20, 255], 1, [37, 19]);
    for submitted in [false, true] {
        let mut renderer = renderer(&device, &scene, &assets, 49164 + seed);
        encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        drop(renderer.upload_pool.begin(&device).unwrap());
        let budget = renderer.scene.target_budget.clone();
        let lighting_budget = renderer.scene.local_lighting.budget.clone();
        let targets = renderer.scene.targets.as_ref().unwrap();
        // Uniform种子会占身份；按实际附件id推进灯域凭证，不能写死id顺序。
        let last_target_id = targets
            .resource_leases()
            .iter()
            .map(|lease| lease.id())
            .max()
            .unwrap();
        let collision_lease = loop {
            let mut reservation = lighting_budget.reserve(64).unwrap();
            let lease = reservation.lease(64).unwrap();
            if targets
                .resource_leases()
                .iter()
                .any(|target| target.id() == lease.id())
            {
                break lease;
            }
            assert!(
                lease.id() < last_target_id,
                "本小场景必须能建立跨域同id碰撞"
            );
        };
        let collision_table =
            crate::canvas_wgpu::scene::light_tables::LightTable::new(&device, collision_lease);
        let collision = collision_table.lease.clone();
        assert!(targets
            .resource_leases()
            .iter()
            .any(|lease| lease.id() == collision.id()));
        let mut pool = FrameUploadPool::new(&device, 65536, 8);
        let mut frame = pool.begin(&device).unwrap();
        targets.retain_resources(&mut frame);
        assert_eq!(frame.test_retained_resource_count(), 3);
        targets.retain_resources(&mut frame);
        assert_eq!(
            frame.test_retained_resource_count(),
            3,
            "A/B与重复retain不可复制guard引用"
        );
        frame.retain_resource(collision.clone());
        assert_eq!(
            frame.test_retained_resource_count(),
            4,
            "另一个预算域的同id凭证不能被误判为同allocation"
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        let sampled = super::probe::draw(&device, &mut encoder, &targets.bloom_a, [3, 2], true);
        assert_eq!(
            (frame.bytes, frame.copy_commands, frame.scatter_dispatches),
            (0, 0, 0)
        );
        assert_eq!(
            budget.used_bytes(),
            49164 + seed,
            "引用不会创建另一版附件费用"
        );
        frame.finish(&mut encoder);
        drop(frame);
        drop(collision);
        drop(collision_table);
        drop(renderer);
        assert_eq!(
            budget.used_bytes(),
            49160,
            "只有命令/日志仍拥有的真实附件须继续收费"
        );
        assert_eq!(lighting_budget.used_bytes(), 64);
        if submitted {
            queue.submit([encoder.finish()]);
            super::probe::assert_black(&read(&sampled, 8, &device, &queue));
        } else {
            drop(encoder);
        }
        assert_eq!(budget.used_bytes(), 49160, "完成/取消标记不等于日志已Drop");
        drop(pool.begin(&device).unwrap());
        assert_eq!(budget.used_bytes(), 0);
        assert_eq!(
            lighting_budget.used_bytes(),
            0,
            "跨域同id依赖也按最后引用退款"
        );
    }
}

#[test]
#[ignore = "真实GPU：空clip不创建或消费附件，active超Device D2 metadata结构化拒绝不触发GPUcreate"]
fn empty_views_leave_targets_untouched_and_oversized_active_metadata_rejects_early() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let mut empty = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config(seed));
    for extent in [[64, 64], [0, 64], [64, 0]] {
        let pending = encode_requests(&mut empty, &device, &queue, [64, 64], extent, &[]).unwrap();
        assert!(empty.scene.targets.is_none());
        assert_eq!(empty.scene.target_budget.used_bytes(), seed);
        assert_eq!(empty.diagnostics().frame_upload_bytes, 0);
        assert_eq!(empty.upload_pool.test_pending_transfer_count(), 0);
        queue.submit([pending.encoder.finish()]);
        wait(&device);
    }

    let scene = super::super::texture_uploads::scene();
    let assets = super::super::texture_uploads::assets([180, 30, 20, 255], 1, [37, 19]);
    let mut renderer = renderer(&device, &scene, &assets, 49164 + seed);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    drop(renderer.upload_pool.begin(&device).unwrap());
    let handles = target_handles(&renderer);
    let bindings = target_bindings(&renderer);
    let before = super::super::asset_admission::snapshot(&renderer);
    let mut clipped = request([20, 20]);
    clipped.rect.x = 100;
    clipped.rect.y = 100;
    let empty_frame = encode_requests(
        &mut renderer,
        &device,
        &queue,
        [80, 80],
        [80, 80],
        &[clipped],
    )
    .unwrap();
    assert_eq!(target_handles(&renderer), handles);
    assert_eq!(target_bindings(&renderer), bindings);
    assert_eq!(renderer.scene.target_budget.used_bytes(), 49164 + seed);
    assert_eq!(
        renderer.upload_pool.test_pending_transfer_count(),
        0,
        "完成前缀已清，NoRender新日志不得写Scene/Post uniform"
    );
    queue.submit([empty_frame.encoder.finish()]);
    wait(&device);
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(super::super::asset_admission::snapshot(&renderer), before);
    for extent in [
        [device.limits().max_texture_dimension_2d + 1, 64],
        [64, device.limits().max_texture_dimension_2d + 1],
    ] {
        let request = request([64, 64]);
        assert!(matches!(encode_requests(&mut renderer, &device, &queue,
            [64, 64], extent, &[request]),
            Err(CanvasRenderError::InvalidFrameTargetExtent {
                width, height, max_dimension, ..
            }) if [width, height] == extent && max_dimension == device.limits().max_texture_dimension_2d));
        assert_eq!(target_handles(&renderer), handles);
        assert_eq!(target_bindings(&renderer), bindings);
        assert_eq!(super::super::asset_admission::snapshot(&renderer), before);
        assert_eq!(renderer.scene.target_budget.used_bytes(), 49164 + seed);
    }
    for extent in [[0, 64], [64, 0]] {
        let empty = encode_requests(
            &mut renderer,
            &device,
            &queue,
            [64, 64],
            extent,
            &[request([64, 64])],
        )
        .unwrap();
        assert_eq!(target_handles(&renderer), handles);
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
        queue.submit([empty.encoder.finish()]);
        wait(&device);
        drop(renderer.upload_pool.begin(&device).unwrap());
    }
    // NoRender命令仍由host持有时释放renderer，不应因为误retain旧targets而继续收费。
    let held_empty = encode_requests(
        &mut renderer,
        &device,
        &queue,
        [64, 64],
        [64, 64],
        &[request([0, 0])],
    )
    .unwrap();
    let budget = renderer.scene.target_budget.clone();
    drop((handles, bindings, before));
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0, "空消费guard不得保留旧附件票据");
    drop(held_empty);
}
