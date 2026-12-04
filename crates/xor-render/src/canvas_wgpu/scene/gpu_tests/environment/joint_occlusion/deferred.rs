//! 保持原20Mi联合owner压力；请求C延期时同一获准帧继续B，M1不能阻断推进。
use super::*;

#[test]
#[ignore = "真实GPU：公开Canvas HDR＋M1 Deferred C仍推进B并保留旧Ready A画面"]
fn public_hdr_m1_deferred_c_does_not_block_unfinished_b() {
    let (device, queue) = device(true);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.25; 3]), 1);
    let b = fixtures::analytic(1024, fixtures::Field::Constant([1.0; 3]), 2);
    let c = fixtures::analytic(1024, fixtures::Field::Constant([2.0; 3]), 3);
    let mut pair = support::Pair::new(
        &device,
        &a,
        EnvironmentUpdatePolicy::Bounded,
        20 * 1024 * 1024,
    );
    let actual_a = pair.ready(&device, &queue, &a, "e41-hdr-m1-deferred-a");
    pair.check(actual_a.is_some(), "A必须真实完整Ready后施加原owner压力");
    pair.source(&b);
    let (source_b, _) = pair.step(&device, &queue, "e41-hdr-m1-deferred-b-source");
    pair.check(
        source_b
            .diagnostics
            .environment
            .update
            .as_ref()
            .is_some_and(|u| {
                u.active
                    .as_ref()
                    .is_some_and(|v| v.content_id == a.content_id())
                    && u.candidate
                        .as_ref()
                        .is_some_and(|v| v.content_id == b.content_id())
                    && u.completed_recipes == 0
            }),
        "B实际新源已复制但尚未完整，A仍是唯一FS active",
    );
    pair.source(&c);
    let (deferred, _) = pair.step(&device, &queue, "e41-hdr-m1-deferred-c-first");
    let env = &deferred.diagnostics.environment;
    pair.check(
        env.update.as_ref().is_some_and(|u| {
            u.request_status == EnvironmentRequestStatus::Deferred
                && u.active
                    .as_ref()
                    .is_some_and(|v| v.content_id == a.content_id())
                && u.candidate
                    .as_ref()
                    .is_some_and(|v| v.content_id == b.content_id())
                && u.desired
                    .as_ref()
                    .is_some_and(|v| v.content_id == c.content_id())
        }) && env.cook_required
            && env.evaluation_count > 0
            && env.memory.budget_bytes == 20 * 1024 * 1024,
        "C延期必须同帧继续B原Cook而不扩大预算/提前替换active",
    );
    if let Some(a) = &actual_a {
        pair.failures.extend(comparison::compare(
            "e41-hdr-m1-deferred-still-a",
            &deferred.capture,
            &a.capture,
        ));
    }
    let ready_c = pair.ready(&device, &queue, &c, "e41-hdr-m1-deferred-c-ready");
    pair.check(ready_c.is_some(), "B完成退款后C必须最终真实完整发布");
    if let Some(actual) = ready_c {
        let (scene, assets) = fixtures::scene(&c);
        let reference = super::super::state::fresh_unforced(
            &device,
            &queue,
            &scene,
            &assets,
            super::super::support::config(),
        );
        pair.failures.extend(comparison::compare(
            "e41-hdr-m1-deferred-final-c",
            &actual.capture,
            &reference,
        ));
    }
    pair.finish("e41-hdr-m1-deferred-summary");
}
