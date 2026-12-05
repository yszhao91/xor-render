//! 实际低Storage Device、完整Uniform批次与资产force重建的原子失败/退款重试。
use super::{fixture::*, snapshot::FrozenState, *};

#[test]
#[ignore = "真实GPU：Attributes实际64B材质批次/资产force重建早拒绝，最后读者退款后图像重试"]
fn fallback_uniform_batch_and_asset_rebuild_reject_atomically_then_refund_and_retry_images() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 3,
            ..Default::default()
        }),
    );
    assert!(device.limits().max_storage_buffers_per_shader_stage <= 3);
    let scene = scene(4);
    let initial_assets = assets(1);
    // 144B实际种子 + 1024B新Attributes容量 + 四个64B Uniform = 1424B联合峰值。
    let mut denied = renderer(&device, &scene, &initial_assets, config(1423, false));
    assert!(denied.scene.instance_buffers.storage_buffers().is_none());
    let seed = (
        denied
            .scene
            .instance_buffers
            .attribute_buffer()
            .unwrap()
            .clone(),
        denied
            .scene
            .instance_buffers
            .attribute_lease()
            .unwrap()
            .clone(),
    );
    assert_eq!(seed.0.size(), seed.1.bytes());
    assert_eq!(seed.0.size(), 144);
    let diagnostics = denied.diagnostics().clone();
    assert!(matches!(
        frame::encode(&mut denied, &device, &queue, [64, 64]),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 256,
            reserved_bytes: 1168,
            max_bytes: 1423,
            ..
        })
    ));
    assert_eq!(
        budget(&denied).used_bytes(),
        144,
        "全批拒绝应退还尚未提交的Attributes预留"
    );
    assert_eq!(
        denied.scene.instance_buffers.attribute_buffer().unwrap(),
        &seed.0
    );
    assert!(denied
        .scene
        .instance_buffers
        .attribute_lease()
        .unwrap()
        .same_allocation(&seed.1));
    assert!(denied.scene.materials.is_none());
    assert_eq!(denied.diagnostics(), &diagnostics);
    assert!(denied.assets_dirty && denied.scene_dirty);
    assert_eq!(denied.upload_pool.test_pending_transfer_count(), 0);
    drop((seed, denied));

    let mut renderer = renderer(&device, &scene, &initial_assets, config(1536, false));
    let first = draw(&mut renderer, &device, &queue);
    settle(&mut renderer, &device);
    assert!(renderer.scene.instance_buffers.storage_buffers().is_none());
    let ledger = budget(&renderer);
    assert_eq!(memory(&renderer).attribute_capacity_bytes, 1024);
    assert_eq!(memory(&renderer).material_uniform_capacity_bytes, 256);
    assert_eq!(ledger.used_bytes(), 1280);
    let old_uniforms = uniform_owners(&renderer);
    assert_eq!(old_uniforms.len(), 4);
    let held = frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 0);
    assert_eq!(renderer.diagnostics().uploaded_material_parameter_bytes, 0);
    let old_command = held.encoder.finish();

    let second_assets = assets(2);
    renderer.set_assets(&second_assets);
    let second = draw(&mut renderer, &device, &queue);
    settle(&mut renderer, &device);
    let new_uniforms = uniform_owners(&renderer);
    assert_eq!(new_uniforms.len(), 4);
    for (_, lease) in &new_uniforms {
        assert!(
            old_uniforms
                .iter()
                .all(|(_, old)| !lease.same_allocation(old)),
            "资产force重建不能沿用旧Uniform"
        );
    }
    assert_eq!(memory(&renderer).current_capacity_bytes, 1280);
    assert_eq!(ledger.used_bytes(), 1536);
    frame::compare(
        "binding-fallback-force-second",
        &second,
        &fresh(
            &device,
            &queue,
            &scene,
            &second_assets,
            config(1 << 30, false),
        ),
    );
    assert_eq!(first, second, "未使用资产标记不应改变生产Fragment");
    drop((old_uniforms, new_uniforms));

    let third_assets = assets(3);
    renderer.set_assets(&third_assets);
    let before = FrozenState::capture(&renderer);
    assert!(matches!(
        frame::encode(&mut renderer, &device, &queue, [64, 64]),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 256,
            reserved_bytes: 1536,
            max_bytes: 1536,
            ..
        })
    ));
    before.assert_unchanged(&renderer);
    assert_eq!(ledger.used_bytes(), 1536);
    drop(before);
    // 旧纯Read命令取消后，真正四个Uniform最后owner离开；不制造手工retain假消费者。
    drop(old_command);
    drop((held.output, held.hdr));
    settle(&mut renderer, &device);
    assert_eq!(ledger.used_bytes(), 1280);
    let retried = draw(&mut renderer, &device, &queue);
    frame::compare(
        "binding-fallback-force-retry",
        &retried,
        &fresh(
            &device,
            &queue,
            &scene,
            &third_assets,
            config(1 << 30, false),
        ),
    );
    settle(&mut renderer, &device);
    assert!(!renderer.assets_dirty && !renderer.scene_dirty);
    assert_eq!(ledger.used_bytes(), 1280);
    super::super::image::save("binding-fallback-contract", "json", br#"{"contract":"Attributes/Fallback64 batch and asset force rebuild","performance":"UNMEASURED","native":"UNVERIFIED"}"#);
    drop(renderer);
    assert_eq!(ledger.used_bytes(), 0);
}
