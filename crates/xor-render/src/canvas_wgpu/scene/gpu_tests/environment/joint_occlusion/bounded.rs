//! 每批绝对范围/提交回执沿原Bounded；candidate只在真正完整后进入FS。
use super::*;

#[test]
#[ignore = "真实GPU：公开Canvas HDR Bounded＋M1 SourceCopy/Cook/Promote与Default OFF逐帧一致"]
fn public_hdr_bounded_m1_source_cook_promotion_preserve_complete_active() {
    let (device, queue) = device(true);
    let source = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    let mut pair = support::Pair::new(
        &device,
        &source,
        EnvironmentUpdatePolicy::Bounded,
        256 * 1024 * 1024,
    );
    let (first, _) = pair.step(&device, &queue, "e41-hdr-m1-bounded-source");
    let first_env = &first.diagnostics.environment;
    let first_update = first_env.update.as_ref().unwrap();
    pair.check(
        first_update.source_new_bytes == 4_194_304
            && first_update.active.is_none()
            && first_update
                .candidate
                .as_ref()
                .is_some_and(|c| c.content_id == source.content_id())
            && !first_env.cook_required
            && !first_env.ready,
        "首个实际SourceCopy不得提前Cook或把未完成candidate当active",
    );
    let mut evaluations = first_env.evaluation_count;
    let mut source_bytes = first_env.source_uploaded_bytes;
    let mut recipes = first_env.recipe_count;
    let mut cook_frames = 0;
    let mut final_ready = None;
    for index in 0..512 {
        let (on, off) = pair.step(
            &device,
            &queue,
            &format!("e41-hdr-m1-bounded-batch-{index}"),
        );
        let env = &on.diagnostics.environment;
        evaluations += env.evaluation_count;
        source_bytes += env.source_uploaded_bytes;
        recipes += env.recipe_count;
        cook_frames += usize::from(env.cook_required);
        if support::published(env, &source)
            && support::published(&off.diagnostics.environment, &source)
        {
            final_ready = Some(on);
            break;
        }
        pair.check(
            env.update.as_ref().is_some_and(|u| u.active.is_none()),
            format!("batch{index} 原candidate未完成就提前发布HDR active"),
        );
    }
    pair.check(evaluations == 92_804_600 && recipes == 128 && source_bytes == 4_194_304 && cook_frames > 1,
        format!("原完整工作/分批数不符 eval={evaluations} recipes={recipes} source={source_bytes} Cook={cook_frames}"));
    pair.check(
        final_ready.is_some(),
        "固定512实际提交内没有完整Promote/Ready",
    );
    if let Some(ready) = final_ready {
        pair.check(
            !ready.diagnostics.environment.cook_required
                && ready
                    .diagnostics
                    .environment
                    .memory
                    .current_scratch_capacity_bytes
                    == 0,
            "完整发布帧必须消费完成回执并回收scratch",
        );
        let (scene, assets) = fixtures::scene(&source);
        let reference = super::super::state::fresh_unforced(
            &device,
            &queue,
            &scene,
            &assets,
            super::super::support::config(),
        );
        pair.failures.extend(comparison::compare(
            "e41-hdr-m1-bounded-fresh",
            &ready.capture,
            &reference,
        ));
    }
    let (stable, _) = pair.step(&device, &queue, "e41-hdr-m1-bounded-stable");
    pair.check(
        stable.diagnostics.environment.ready
            && stable.diagnostics.environment.recipe_count == 0
            && stable.diagnostics.environment.source_uploaded_bytes == 0
            && stable.diagnostics.environment.params_uploaded_bytes == 0,
        "Ready稳态联合M1不得伪造环境Copy或Cook事件",
    );
    pair.finish("e41-hdr-m1-bounded-summary");
}
