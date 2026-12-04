//! 取消恢复保留同一账本；旧观测GPU句柄配对租约，低额度不能构造绕过。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：全部取消后Visibility权威新版本仍计旧owner，释放后fresh逐字节图像"]
fn cancelled_visibility_scene_recovers_on_same_budget_without_forgetting_old_versions() {
    let (device, queue) = device(false);
    let mut renderer = renderer(&device, 65, 1 << 20);
    encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    settle(&mut renderer, &device);
    renderer.set_scene(&fixture(257));
    let cancelled = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let old = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap()
        .test_admission_buffers();
    let budget = budget(&renderer);
    let before = memory(&renderer);
    drop(cancelled);
    let frame = renderer.upload_pool.begin(&device).unwrap();
    assert!(frame.scene_rebuild_required);
    drop(frame);
    assert_eq!(budget.used_bytes(), before.current_capacity_bytes);
    let recovered = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let current = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap()
        .test_admission_buffers();
    for index in 0..4 {
        assert_ne!(old[index], current[index]);
    }
    assert_eq!(
        budget.used_bytes(),
        memory(&renderer).current_capacity_bytes
            + before.catalog_capacity_bytes
            + before.visible_capacity_bytes
            + before.indirect_capacity_bytes
            + before.hierarchy_capacity_bytes
    );
    drop(old);
    let actual = recovered.submit(&device, &queue);
    compare(
        "visibility-cancel-recovery",
        &actual,
        &fresh(&device, &queue, &fixture(257)),
    );
    settle(&mut renderer, &device);
    assert_eq!(
        budget.used_bytes(),
        memory(&renderer).current_capacity_bytes
    );
}

#[test]
#[ignore = "真实GPU：Visibility固定种子在渲染器构造时结构化拒绝，不能先超额分配"]
fn tiny_visibility_budget_refuses_renderer_fixed_seed_admission() {
    let (device, _) = device(false);
    let params = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(256) * 16;
    let mut config = super::super::texture_uploads::config();
    config.gpu_visibility = true;
    config.visibility_budget_bytes = params - 1;
    assert!(
        matches!(WgpuCanvasRenderer::try_with_config(&device, FORMAT, 1, config),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "GPU可见性缓冲", requested_bytes,
                reserved_bytes, max_bytes,
            }) if requested_bytes == params && reserved_bytes == 0 && max_bytes == params - 1)
    );
}
