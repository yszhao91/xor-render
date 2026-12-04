//! 一次真实M1合同覆盖合法两种相机、全部NPOT/条带、空背景和取消恢复。
use super::*;

#[test]
#[ignore = "真实GPU：Reverse-Z M1全NPOT mip保守min、两种相机、条带、取消/旧命令和退款"]
fn production_reverse_z_hzb_uses_conservative_min_for_every_actual_npot_mip() {
    let ctx = fixture::context();
    let (source, assets) = fixture::inputs();
    let requests = fixture::requests();
    let mut renderer = fixture::renderer(&ctx, &source, &assets);
    let budget = renderer.scene.occlusion.test_budget();
    let baseline = fixture::draw(&mut renderer, &ctx, fixture::EXTENT, &requests);
    observation::save_image("e67-m1-baseline", &baseline);
    let original = observation::observe(&ctx, &renderer, "e67-m1-baseline", false, true);
    let diagnostics = renderer.diagnostics();
    let build = diagnostics
        .cpu_pass_timings
        .iter()
        .find(|p| p.pass == ProductionPass::HzbBuild)
        .unwrap();
    let mip_count: u32 = renderer
        .scene
        .occlusion
        .test_views()
        .iter()
        .map(|v| v.mips.len() as u32)
        .sum();
    assert!(
        build.work.compute_dispatches > mip_count,
        "Device实际单轴1组必须执行多个完整条带"
    );
    assert!(budget.used_bytes() > 0);

    // 新extent生成真正不同M1 textures；A/B按生产编码顺序提交，不伪称任意逆序快照。
    drop(renderer.upload_pool.begin(ctx.device()).unwrap());
    let old_views = renderer.scene.occlusion.test_views();
    let old_pending = encode(
        &mut renderer,
        &ctx,
        fixture::EXTENT,
        &requests,
        1,
        true,
        true,
    )
    .unwrap();
    let next_pending = encode(&mut renderer, &ctx, [39, 25], &requests, 1, true, true).unwrap();
    let next_views = renderer.scene.occlusion.test_views();
    for (old, new) in old_views.iter().zip(&next_views) {
        assert_ne!(old.depth.0, new.depth.0);
        assert!(!old.depth.1.same_allocation(&new.depth.1));
    }
    let old_image = old_pending.submit(&ctx);
    observation::save_image("e67-m1-old-command", &old_image);
    assert_eq!(old_image.output, baseline.output);
    assert_eq!(old_image.hdr, baseline.hdr);
    let old_pixels: Vec<_> = old_views
        .iter()
        .map(|v| observation::pixels(&ctx, v, "e67-m1-old-owner").1)
        .collect();
    assert_eq!(old_pixels, original, "旧owner真实mips仍来自A命令");
    next_pending.submit(&ctx);
    drop(old_views);
    drop(next_views);

    // 真取消区间不提交、不回读；后续公开入口须重建M1并恢复同一作者输出。
    drop(renderer.upload_pool.begin(ctx.device()).unwrap());
    let canceled = encode(&mut renderer, &ctx, [41, 27], &requests, 1, true, true).unwrap();
    let canceled_views = renderer.scene.occlusion.test_views();
    drop(canceled);
    assert!(renderer.upload_pool.scene_recovery_pending());
    let recovered = fixture::draw(&mut renderer, &ctx, fixture::EXTENT, &requests);
    observation::save_image("e67-m1-recovered", &recovered);
    assert_eq!(recovered.output, baseline.output);
    assert_eq!(recovered.hdr, baseline.hdr);
    assert_eq!(
        observation::observe(&ctx, &renderer, "e67-m1-recovered", false, false),
        original
    );
    for (old, now) in canceled_views
        .iter()
        .zip(renderer.scene.occlusion.test_views())
    {
        assert!(!old.hzb.1.same_allocation(&now.hzb.1));
    }
    drop(canceled_views);
    assert!(!renderer.upload_pool.scene_recovery_pending());

    let mut empty = source.clone();
    empty.objects.clear();
    renderer.set_scene(&empty);
    fixture::draw(&mut renderer, &ctx, fixture::EXTENT, &requests);
    observation::observe(&ctx, &renderer, "e67-m1-empty", true, false);
    renderer.set_scene(&source);
    fixture::draw(&mut renderer, &ctx, fixture::EXTENT, &requests);
    drop(renderer.upload_pool.begin(ctx.device()).unwrap());
    let frame_index = renderer.diagnostics().frame_index;
    encode(&mut renderer, &ctx, fixture::EXTENT, &[], 1, true, false)
        .unwrap()
        .submit(&ctx);
    assert!(!renderer.scene.occlusion.has_render_work());
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    assert_eq!(
        renderer.diagnostics().frame_index,
        frame_index,
        "NoRender不冒充新M1帧"
    );
    let final_pending = encode(
        &mut renderer,
        &ctx,
        fixture::EXTENT,
        &requests,
        1,
        true,
        true,
    )
    .unwrap();
    let held = budget.used_bytes();
    drop(renderer);
    observation::json(
        "e67-m1-last-command-held",
        serde_json::json!({"m1_used":budget.used_bytes(),"m1_before_drop":held}),
    );
    assert!(budget.used_bytes() > 0, "真正未提交命令持有M1读写票据");
    let final_image = final_pending.submit(&ctx);
    observation::save_image("e67-m1-last-command", &final_image);
    assert_eq!(final_image.output, baseline.output);
    assert_eq!(final_image.hdr, baseline.hdr);
    readback::wait(ctx.device());
    observation::json(
        "e67-m1-final-refund",
        serde_json::json!({"m1_used":budget.used_bytes(),"m2":"OPEN"}),
    );
    assert_eq!(
        budget.used_bytes(),
        0,
        "最后实际owner/命令退出，原M1账本归零"
    );
}
