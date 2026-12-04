//! 两张真实Projection grid分别计费；Ready/取消退役不能越过最后配对owner。
use super::*;

#[test]
#[ignore = "真实GPU：V2两grid各98304B，host-held CS和配对观察最后owner逐张退款"]
fn projection_grids_remain_charged_until_each_last_actual_owner_drops() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([2.0; 3]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let account = renderer.scene.environment.test_budget();
    let first = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let second = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let outputs = renderer.scene.environment.test_outputs().unwrap();
    let radiance = outputs.projection_radiance.as_ref().unwrap().clone();
    let directions = outputs.projection_directions.as_ref().unwrap().clone();
    assert_eq!(
        (radiance.lease.bytes(), directions.lease.bytes()),
        (98304, 98304)
    );
    assert_ne!(radiance.texture, directions.texture);
    assert!(!radiance.lease.same_allocation(&directions.lease));
    drop(outputs); // 只保留被检查的两张实际grid，不由其它scratch观察者延长收费。
    let actual = first.submit(&device, &queue);
    support::save_frame("e36-v2-grid-lease-first", &actual);
    let empty = state::no_render(&mut renderer, &device, &queue);
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    let stats = renderer.scene.environment.stats();
    assert!(stats.ready);
    assert_eq!(stats.memory.current_scratch_capacity_bytes, 0);
    let ready = renderer.scene.environment.test_outputs().unwrap();
    assert!(ready.projection_radiance.is_none() && ready.projection_directions.is_none());
    drop(ready);
    let current = stats.memory.current_capacity_bytes;
    assert!(
        account.used_bytes() > current + 196608,
        "B实际CS仍拥有其它scratch"
    );
    // A已完成且queue排序保证grid有效；真实RGBA32F回读不会提交或取消B。
    capture_projection::read(&radiance, 0, &device, &queue, "e36-v2-grid-lease-radiance");
    capture_projection::read(
        &directions,
        0,
        &device,
        &queue,
        "e36-v2-grid-lease-directions",
    );
    drop(second);
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(
        account.used_bytes(),
        current + 196608,
        "取消B只退役原纯读，NoRender不继承grid；配对观察者仍是实际owner"
    );
    drop(radiance);
    assert_eq!(account.used_bytes(), current + 98304);
    drop(directions);
    assert_eq!(account.used_bytes(), current);
    let expected = state::fresh(&device, &queue, &scene, &assets, support::config());
    support::save_frame("e36-v2-grid-lease-fresh", &expected);
    assert_eq!(actual, expected);
    drop(renderer);
    assert_eq!(account.used_bytes(), 0);
    drop(empty);
    assert_eq!(account.used_bytes(), 0);
    support::save_report(
        "e36-v2-grid-last-owner",
        serde_json::json!({
            "grid_capacity_bytes_each":98304, "ready_current_scratch_bytes":0,
            "no_render_read_resources":0, "paired_last_owner_refunds":[98304,98304],
            "host_held_cs_retains_before_cancel":true, "logical_capacity_not_vram":true,
        }),
    );
}
