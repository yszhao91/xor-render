//! 真旧未提交帧按顺序读回；取消通过原FrameParticipant释放PSO/TargetLease。
use super::*;
pub(super) fn run(context: &Arc<xor_gpu::GpuContext>, p: &project::Project) {
    let mut renderer = fixture::renderer(
        context,
        p,
        SceneMsaaMode::Disabled,
        TemporalAaMode::Disabled,
        false,
        false,
        true,
    );
    let before = capture::run(&mut renderer, context, p, "life-surface-baseline", false, 0);
    fixture::settle(&mut renderer, context);
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let surface_live = counter.live();
    assert!(surface_live > 0);
    fixture::set_post(&mut renderer, p, true, true);
    let requests = fixture::requests(&renderer, false);
    let old = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    let old_id = renderer
        .scene
        .author_post
        .output_allocation()
        .unwrap()
        .lease()
        .id();
    assert_eq!(counter.live(), surface_live + 1);
    // 同program再编码候选：不能覆盖仍在原host手里的输出allocation。
    let second = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    let second_id = renderer
        .scene
        .author_post
        .output_allocation()
        .unwrap()
        .lease()
        .id();
    assert_ne!(old_id, second_id);
    fixture::set_post(&mut renderer, p, false, true);
    let requests = fixture::requests(&renderer, false);
    let new = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    assert!(renderer.scene.author_post.output_allocation().is_none());
    assert_eq!(
        counter.live(),
        surface_live + 1,
        "current已移除，原FrameUploads旧读者仍须付Post PSO费"
    );
    let old_data = old.submit(context, p, "life-held-old");
    let old_values = oracle::depth_scale(&before, &old_data);
    let second_data = second.submit(context, p, "life-held-second");
    oracle::depth_scale(&before, &second_data);
    let new_data = new.submit(context, p, "life-new-none");
    oracle::equal(&before, &new_data);
    drop((old_data, second_data, new_data));
    fixture::settle(&mut renderer, context);
    assert_eq!(counter.live(), surface_live);
    // 再建一次真实Post帧，不提交；drop renderer后只剩原frame/capture读者。
    fixture::set_post(&mut renderer, p, true, true);
    let requests = fixture::requests(&renderer, false);
    let cancelled = capture::encode(&mut renderer, context, &requests, 0).unwrap();
    let held_post = renderer
        .scene
        .author_post
        .output_allocation()
        .unwrap()
        .lease()
        .id();
    let capture_bytes = cancelled.capture.logical_bytes();
    let budget = renderer.scene.target_budget.clone();
    let retained = budget.used_bytes();
    assert_eq!(counter.live(), surface_live + 1);
    drop(before);
    drop(renderer);
    assert_eq!(
        counter.live(),
        surface_live + 1,
        "旧encoded保活真正Surface与Graphics PSO，不能只留数字票据"
    );
    assert!(
        budget.used_bytes() > 0,
        "原FrameUploads/捕获必须保留实际in-flight资源计费"
    );
    let after_drop = budget.used_bytes();
    assert!(
        after_drop
            >= capture_bytes + 8 * u64::from(fixture::EXTENT[0]) * u64::from(fixture::EXTENT[1]),
        "捕获自身之外的实际Post source lease仍须收费"
    );
    cancelled.cancel();
    super::super::fixture::wait(context, None);
    assert_eq!(counter.live(), 0, "最后旧host真正取消才退原同counter");
    assert_eq!(
        budget.used_bytes(),
        0,
        "原pool、捕获、frame最后读者均释放后准确退款"
    );
    p.record("encoded-lifetime",json!({"surface_author_live":surface_live,"old_post_allocation":old_id,"second_post_allocation":second_id,"cancelled_post_allocation":held_post,"held_old_values":old_values,"retained_before_renderer_drop":retained,"retained_after_renderer_drop":after_drop,"capture_own_logical_bytes":capture_bytes,"after_last_cancel_programs":counter.live(),"after_last_cancel_bytes":budget.used_bytes(),"original_frame_participants":true}));
}
