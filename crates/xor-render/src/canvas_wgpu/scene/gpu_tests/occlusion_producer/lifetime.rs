//! 真实encoded/read guard的寿命；prefix完成不代表仍在宿主里的更早command已释放。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实GPU：旧未提交producer资源跨完成prefix收费、取消/NoRender不继承旧只读票据"]
fn held_earlier_commands_keep_old_pyramid_capacity_after_completed_prefix() {
    let (device, queue) = device(false);
    let renderer = support::renderer(&device, &queue, [7, 5]);
    let mut state = OcclusionProducer::new(ResourceBudget::with_initial(1024 * 1024 * 1024, 0).0);
    let account = state.test_budget();
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let first = support::plan(&state, &renderer, &device, [7, 5], 1).unwrap();
    support::commit(&mut state, &renderer, &device, first);
    let current_a = account.used_bytes();
    let pair = state.test_views().pop().unwrap();
    let old_textures = pair.depth.1.bytes() + pair.hzb.1.bytes();
    let (held, _, work) = support::encode(&mut state, &renderer, &device, &mut pool, None);
    work.assert_actual();
    let renderer_b = support::renderer(&device, &queue, [9, 7]);
    let next = support::plan(&state, &renderer_b, &device, [9, 7], 2).unwrap();
    support::commit(&mut state, &renderer_b, &device, next);
    assert!(!pair
        .depth
        .1
        .same_allocation(&state.test_views().pop().unwrap().depth.1));
    drop(pair);
    let current_b = state.stats().current_capacity_bytes;
    let peak = account.used_bytes();
    assert!(peak > current_b && current_a >= old_textures);
    let (second, _, work) = support::encode(&mut state, &renderer_b, &device, &mut pool, None);
    work.assert_actual();
    queue.submit([second.finish()]);
    readback::wait(&device);
    // pool清已完成prefix；held仍有独立actual completion guard和旧票据，不能拿pending.len当活版本数。
    let mut empty = pool.begin(&device).unwrap();
    let mut no_render = device.create_command_encoder(&Default::default());
    empty.finish(&mut no_render);
    assert_eq!(account.used_bytes(), peak);
    drop(held);
    assert_eq!(
        account.used_bytes(),
        current_b,
        "最后旧command owner取消后才退款"
    );
    queue.submit([no_render.finish()]);
    readback::wait(&device);
    assert_eq!(account.used_bytes(), current_b);
    assert_eq!(
        pool.test_last_read_resource_count(),
        0,
        "NoRender不能继承seed/HZB纯读票据"
    );
}

#[test]
#[ignore = "真实GPU：全量新附件少1B预算拒绝保持current handles/leases，未消费计划完整退款"]
fn producer_budget_rejection_preserves_old_resources_and_unused_plan_rolls_back() {
    let (device, queue) = device(false);
    let renderer = support::renderer(&device, &queue, [64, 64]);
    let mut probe = OcclusionProducer::new(ResourceBudget::with_initial(1024 * 1024 * 1024, 0).0);
    let seed = support::plan(&probe, &renderer, &device, [7, 5], 1).unwrap();
    support::commit(&mut probe, &renderer, &device, seed);
    let initial = probe.stats().current_capacity_bytes;
    let probe_plan = support::plan(&probe, &renderer, &device, [9, 7], 1).unwrap();
    let peak = probe.test_budget().used_bytes();
    drop(probe_plan);
    assert_eq!(probe.test_budget().used_bytes(), initial);
    let account = ResourceBudget::with_initial(peak - 1, 0).0;
    let mut state = OcclusionProducer::new(account.clone());
    let first = support::plan(&state, &renderer, &device, [7, 5], 1).unwrap();
    support::commit(&mut state, &renderer, &device, first);
    let old = state.test_views().pop().unwrap();
    assert!(matches!(
        support::plan(&state, &renderer, &device, [9, 7], 1),
        Err(OcclusionProducerError::Budget { .. })
    ));
    let now = state.test_views().pop().unwrap();
    assert!(old.depth.1.same_allocation(&now.depth.1));
    assert!(old.hzb.1.same_allocation(&now.hzb.1));
    assert_eq!(old.depth.0, now.depth.0);
    assert_eq!(old.hzb.0, now.hzb.0);
    assert_eq!(account.used_bytes(), initial);
    // 窄quota约束actual old+new，不改变原上传预算或靠提前drop旧有效缓存绕过拒绝。
}
