//! 旧纯读host在后提交完成前缀后仍收费；整批拒绝先于CPU身份、场景与Copy提交。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：Visibility旧host最后owner、联合早拒绝及释放后fresh逐字节图像"]
fn visibility_growth_accounts_old_command_versions_and_refuses_before_business_commit() {
    let (device, queue) = device(false);
    let a = planned_capacity(&device, 1);
    let b = planned_capacity(&device, 65);
    let c = planned_capacity(&device, 257);
    let params = 4096;
    let limit = b + c - params;
    let mut renderer = renderer(&device, 1, limit);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    assert_eq!(memory(&renderer).current_capacity_bytes, a);
    let held = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let held_command = held.encoder.finish();
    renderer.set_scene(&fixture(65));
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare(
        "visibility-budget-b",
        &actual,
        &fresh(&device, &queue, &fixture(65)),
    );
    settle(&mut renderer, &device);
    let budget = budget(&renderer);
    assert_eq!(budget.used_bytes(), a + b - params);
    let buffers = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap()
        .test_admission_buffers();
    let references = identities(&renderer);
    let mesh = renderer.scene.mesh.instances.clone();
    renderer.set_scene(&fixture(257));
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
    );
    let diagnostics = renderer.diagnostics().clone();
    let transfers = renderer.upload_pool.test_pending_transfer_count();
    for _ in 0..2 {
        assert!(matches!(encode(&mut renderer, &device, &queue, [64, 64]),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "GPU可见性缓冲", requested_bytes, reserved_bytes, max_bytes,
            }) if requested_bytes == c - params && reserved_bytes == a + b - params && max_bytes == limit));
        assert_eq!(
            renderer
                .scene
                .visibility
                .as_ref()
                .unwrap()
                .scene
                .as_ref()
                .unwrap()
                .test_admission_buffers(),
            buffers
        );
        assert_eq!(identities(&renderer), references);
        assert_eq!(renderer.scene.mesh.instances, mesh);
        assert_eq!(
            (
                renderer.assets_dirty,
                renderer.scene_dirty,
                renderer.lighting_dirty
            ),
            dirty
        );
        assert_eq!(renderer.diagnostics(), &diagnostics);
        assert_eq!(
            renderer.upload_pool.test_pending_transfer_count(),
            transfers
        );
        assert_eq!(budget.used_bytes(), a + b - params);
    }
    drop(buffers);
    drop(held_command);
    drop((held.hdr, held.output));
    assert_eq!(budget.used_bytes(), b);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    compare(
        "visibility-budget-c-retry",
        &actual,
        &fresh(&device, &queue, &fixture(257)),
    );
    settle(&mut renderer, &device);
    assert_eq!(budget.used_bytes(), c);
    assert_eq!(
        renderer
            .diagnostics()
            .visibility_buffer_memory
            .current_capacity_bytes,
        c
    );
}

#[test]
#[ignore = "真实GPU：兼容来源重排仅新树收费，目录/BG稳定，旧树纯读host仍保留"]
fn compatible_reorder_charges_only_replacement_hierarchy_and_keeps_catalog_identity() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 257, 1 << 20);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    let before = memory(&renderer);
    let old = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap()
        .test_admission_buffers();
    let held = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let held_command = held.encoder.finish();
    let mut changed = fixture(257);
    changed.objects.reverse();
    renderer.set_scene(&changed);
    let actual = encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    assert!(renderer.diagnostics().spatial.tree_rebuilt);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    let current = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap()
        .test_admission_buffers();
    for index in 0..3 {
        assert_eq!(old[index], current[index]);
    }
    assert_ne!(old[3], current[3]);
    compare(
        "visibility-tree-only-reorder",
        &actual,
        &fresh(&device, &queue, &changed),
    );
    settle(&mut renderer, &device);
    assert_eq!(
        memory(&renderer).live_capacity_bytes,
        before.current_capacity_bytes + before.hierarchy_capacity_bytes
    );
    drop(old);
    assert_eq!(
        memory(&renderer).retained_capacity_bytes,
        before.hierarchy_capacity_bytes
    );
    drop(held_command);
    assert_eq!(memory(&renderer).retained_capacity_bytes, 0);
}
