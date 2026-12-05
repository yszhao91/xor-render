//! 原256MiB域下最大B/C整体准入延期；实际observer最后释放才能退款。
use super::super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentTestOutputs;

fn unique_candidate_bytes(value: &EnvironmentTestOutputs) -> u64 {
    // DFG与active A共享，故只算B的不同allocation；recipe slab不是本观察者资源。
    let leases = [
        &value.diffuse.lease,
        &value.prefilter.lease,
        &value.params.lease,
        &value.panorama.as_ref().unwrap().lease,
        &value.source_cube.as_ref().unwrap().lease,
        &value.projection_radiance.as_ref().unwrap().lease,
        &value.projection_directions.as_ref().unwrap().lease,
    ];
    for (index, lease) in leases.iter().enumerate() {
        assert!(leases[..index]
            .iter()
            .all(|old| !old.same_allocation(lease)));
    }
    leases.into_iter().map(|lease| lease.bytes()).sum()
}

#[test]
#[ignore = "真实GPU：AReady+BMax+CMax原256MiB延期，B前进/过期退役/observer最后owner精确退款"]
fn maximum_c_is_deferred_until_obsolete_b_last_owner_releases() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.5; 3]), 1);
    let b = fixtures::analytic(4096, fixtures::Field::Constant([1.0; 3]), 2);
    let c = fixtures::analytic(4096, fixtures::Field::Constant([2.0; 3]), 3);
    let (scene, assets) = fixtures::scene(&a);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let actual_a = support::ready(&mut renderer, &device, &queue, &a, "e39-max-defer-a");
    let budget = renderer.scene.environment.test_budget();
    support::set_source(&mut renderer, &b);
    let (_, first) = support::step(&mut renderer, &device, &queue, "e39-max-defer-b-source");
    assert_eq!(support::update(&first).source_new_bytes, 8_388_608);
    assert_eq!(budget.used_bytes(), 143_072_456);
    let old_b = renderer.scene.environment.test_candidate_outputs().unwrap();
    let owned_bytes = unique_candidate_bytes(&old_b);
    assert_eq!(owned_bytes, 138_657_824);
    let a_outputs = renderer.scene.environment.test_outputs().unwrap();
    assert!(old_b.dfg.lease.same_allocation(&a_outputs.dfg.lease));
    drop(a_outputs);
    // 此处是整个最大新版本138,697,760B，不能拿8MiB本批Copy替代常驻预算。
    assert_eq!(
        budget.used_bytes().checked_add(138_697_760),
        Some(281_770_216)
    );
    assert_eq!(budget.limit_bytes(), 256 * 1024 * 1024);
    support::set_source(&mut renderer, &c);
    let mut saw_b_cook = false;
    let mut retired = false;
    for index in 0..512 {
        let (capture, diagnostics) = support::step(
            &mut renderer,
            &device,
            &queue,
            &format!("e39-max-defer-c-{index}"),
        );
        let update = support::update(&diagnostics);
        assert_eq!(update.request_status, EnvironmentRequestStatus::Deferred);
        assert_eq!(update.desired.as_ref().unwrap().content_id, c.content_id());
        assert_eq!(update.active.as_ref().unwrap().content_id, a.content_id());
        support::frame::compare(
            &format!("e39-max-defer-still-a-{index}"),
            &capture,
            &actual_a,
        );
        if let Some(candidate) = &update.candidate {
            assert_eq!(candidate.content_id, b.content_id());
            saw_b_cook |= diagnostics.evaluation_count > 0;
        } else if update.defer_reason
            == Some(crate::production::EnvironmentDeferReason::ExternalOwners)
        {
            retired = true;
            break;
        }
    }
    assert!(
        retired && saw_b_cook,
        "延期C必须允许B实际完成并退役，不能永久阻止进度"
    );
    drop(renderer.upload_pool.begin(&device).unwrap());
    let before_drop = budget.used_bytes();
    assert_eq!(before_drop, 4_374_696 + owned_bytes);
    drop(old_b);
    assert_eq!(budget.used_bytes(), before_drop - owned_bytes);
    let actual_c = support::ready(&mut renderer, &device, &queue, &c, "e39-max-defer-c-ready");
    let (scene_c, assets_c) = fixtures::scene(&c);
    let expected_c = support::immediate(&device, &queue, &scene_c, &assets_c);
    support::frame::compare("e39-max-defer-final-c", &actual_c, &expected_c);
}
