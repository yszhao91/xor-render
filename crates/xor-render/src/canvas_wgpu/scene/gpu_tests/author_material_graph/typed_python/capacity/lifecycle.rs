//! 删除程序同时覆盖未激活附件组合；current移除不代表旧编码读者已可退款。
use super::*;
use life_support::*;
#[test]
#[ignore = "实际GPU：17程序删1，inactive输出组合裁剪、未变Owner复用、旧帧与最后退款"]
fn typed_python_gpu_capacity_removes_only_deleted_program_in_inactive_outputs() {
    let context = base::context(false);
    let f = fixture::input(17, true);
    let label = "typed-python-capacity-delete";
    let mut renderer = fixture::renderer(&context, &f);
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let image = capture::submit(
        pending(&mut renderer, &context, &f.actual, true),
        &context,
        &format!("{label}-initial"),
    );
    let full = reference(
        &context,
        &f,
        &f.reference,
        true,
        &format!("{label}-full-builtin"),
    );
    capture::equal_surface(&image, &full);
    let held_full = pending(&mut renderer, &context, &f.actual, true);
    // 两种输出均在同一Renderer编码；尚不提交更新后的claim跨过旧读者。
    let held_reduced = pending(&mut renderer, &context, &f.actual, false);
    let before = measure::owners(&renderer);
    let digest = f.programs[16].value.digest();
    let owners = arcs(&renderer);
    let retired = owners
        .iter()
        .filter(|o| o.program().digest() == digest)
        .map(Arc::downgrade)
        .collect::<Vec<_>>();
    let retired_pipelines = owners
        .iter()
        .filter(|o| o.program().digest() == digest)
        .map(|o| o.pipeline_count())
        .sum::<u32>();
    assert!(
        retired.len() >= 3,
        "必须涵盖Main及active/inactive Surface组合"
    );
    drop(owners);
    let live_before = counter.live();
    let mut deleted = f.actual.clone();
    deleted.objects.pop();
    let mut oracle = f.reference.clone();
    oracle.objects.pop();
    renderer.set_scene(&deleted);
    let updated = pending(&mut renderer, &context, &deleted, false);
    let after = measure::owners(&renderer);
    assert!(
        after.iter().all(|v| !v.selected.contains(&digest)),
        "inactive Surface组合也必须剔除已删程序"
    );
    assert_reused(&before, &after, Some(digest));
    assert!(
        retired.iter().all(|o| o.upgrade().is_some()),
        "两个真实旧编码仍持完整原Owner"
    );
    capture::equal_surface(
        &capture::submit(held_full, &context, &format!("{label}-held-full")),
        &full,
    );
    let reduced = reference(
        &context,
        &f,
        &f.reference,
        false,
        &format!("{label}-reduced-builtin"),
    );
    capture::equal_surface(
        &capture::submit(held_reduced, &context, &format!("{label}-held-reduced")),
        &reduced,
    );
    let expected = reference(
        &context,
        &f,
        &oracle,
        false,
        &format!("{label}-deleted-builtin"),
    );
    let image = capture::submit(updated, &context, &format!("{label}-deleted"));
    capture::equal_surface(&image, &expected);
    support::visible(&image, 16);
    let image = capture::submit(
        pending(&mut renderer, &context, &deleted, false),
        &context,
        &format!("{label}-retired"),
    );
    capture::equal_surface(&image, &expected);
    assert!(
        retired.iter().all(|o| o.upgrade().is_none()),
        "GPU完成且下一帧回收后旧Owner全部退款"
    );
    assert_eq!(counter.live(), live_before - retired_pipelines);
    let live_after = counter.live();
    let final_pending = pending(&mut renderer, &context, &deleted, false);
    drop(renderer);
    capture::equal_surface(
        &capture::submit(final_pending, &context, &format!("{label}-final")),
        &expected,
    );
    assert_eq!(counter.live(), 0);
    fact(
        &format!("{label}-facts"),
        serde_json::json!({"removed_digest":digest,"before_programs":17,"after_programs":16,
        "retired_owner_count":retired.len(),"retired_pipelines":retired_pipelines,"live_before":live_before,
        "live_after":live_after,"live_final":counter.live(),"unchanged_owner_reused":true,"inactive_output_pruned":true}),
    );
}
