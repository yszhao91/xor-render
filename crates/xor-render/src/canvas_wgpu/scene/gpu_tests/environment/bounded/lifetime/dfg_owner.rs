//! 真实末DFG绑定及票据最后owner；旧批先提交，晚完成不能推进新候选。
use super::super::*;

#[test]
#[ignore = "真实GPU：DFG-only旧host退役scratch、实际配对observer最后退款、旧B回调隔离C"]
fn last_dfg_host_and_observer_keep_only_actual_accesses_after_candidate_replacement() {
    let (device, queue) = device(false);
    let b = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    let c = fixtures::analytic(1024, fixtures::Field::Constant([1.0; 3]), 2);
    let (scene, assets) = fixtures::scene(&b);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let budget = renderer.scene.environment.test_budget();
    let mut last = None;
    for index in 0..512 {
        let pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        let diagnostics = renderer.diagnostics().environment.clone();
        support::quota(&diagnostics);
        let progress = support::update(&diagnostics);
        if diagnostics.dfg_cook_required
            && progress.completed_recipes + diagnostics.recipe_count == progress.total_recipes
        {
            last = Some((pending, diagnostics));
            break;
        }
        let image = pending.submit(&device, &queue);
        super::super::super::support::save_frame(&format!("e39-dfg-owner-prefix-{index}"), &image);
    }
    let (old_host, diagnostics) = last.expect("实际前缀必须到达未提交的末DFG-only批");
    let progress = support::update(&diagnostics);
    assert_eq!(diagnostics.recipe_count, 1, "原128×64×512已占满4Mi单批额度");
    // DFG原始512samples；单64行stripe是128×64×512，不是256samples的2Mi。
    assert_eq!(
        diagnostics.evaluation_count,
        u64::from(diagnostics.recipe_count) * 128 * 64 * 512
    );
    let (old_groups, old_leases) = renderer
        .scene
        .environment
        .test_scheduled_cook_resources()
        .unwrap();
    assert_eq!(old_groups.len(), diagnostics.recipe_count as usize);
    assert_eq!(
        old_leases.len(),
        2,
        "真实DFG-only只读slab并写DFG，不继承全部scratch"
    );
    let expected_slab = u64::from(progress.total_recipes) * 256;
    assert_eq!(
        old_leases.iter().map(|lease| lease.bytes()).sum::<u64>(),
        expected_slab + 131_072
    );
    {
        let outputs = renderer.scene.environment.test_candidate_outputs().unwrap();
        assert!(old_leases
            .iter()
            .any(|lease| lease.same_allocation(&outputs.dfg.lease)));
        for source in [
            outputs.panorama.as_ref(),
            outputs.source_cube.as_ref(),
            outputs.projection_radiance.as_ref(),
            outputs.projection_directions.as_ref(),
        ] {
            assert!(old_leases
                .iter()
                .all(|lease| !lease.same_allocation(&source.unwrap().lease)));
        }
    }
    support::set_source(&mut renderer, &c);
    let new_host = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let admitted = renderer.diagnostics().environment.clone();
    let new_progress = support::update(&admitted);
    assert_eq!(
        new_progress.candidate.as_ref().unwrap().content_id,
        c.content_id()
    );
    assert_eq!(new_progress.completed_recipes, 0);
    assert_eq!(new_progress.source_new_bytes, 4_194_304);
    assert_eq!(
        admitted.memory.retained_capacity_bytes,
        expected_slab + 131_072
    );
    assert_eq!(
        budget.used_bytes(),
        admitted.memory.current_capacity_bytes + expected_slab + 131_072
    );
    // C已编码但未提交；严格按旧B→新C的原编码顺序提交，绝不乱序提交旧source。
    old_host.submit(&device, &queue);
    assert_eq!(
        budget.used_bytes(),
        admitted.memory.current_capacity_bytes + expected_slab + 131_072,
        "完成guard释放后真实BG+paired Lease observer仍是最后owner"
    );
    new_host.submit(&device, &queue);
    drop(renderer.upload_pool.begin(&device).unwrap());
    let before_drop = budget.used_bytes();
    drop(old_groups);
    drop(old_leases);
    assert_eq!(budget.used_bytes(), before_drop - expected_slab - 131_072);
    let (_, retry) = support::step(
        &mut renderer,
        &device,
        &queue,
        "e39-dfg-old-complete-c-cook",
    );
    let progress = support::update(&retry);
    assert_eq!(
        progress.candidate.as_ref().unwrap().content_id,
        c.content_id()
    );
    assert_eq!(progress.completed_source_rows, 512);
    assert_eq!(
        progress.completed_recipes, 0,
        "旧B真实完成不能推进新C recipe前缀"
    );
    assert!(retry.evaluation_count > 0);
    let actual_c = support::ready(&mut renderer, &device, &queue, &c, "e39-dfg-owner-c-ready");
    let (scene_c, assets_c) = fixtures::scene(&c);
    let expected_c = support::immediate(&device, &queue, &scene_c, &assets_c);
    support::frame::compare("e39-dfg-owner-final-c", &actual_c, &expected_c);
}
