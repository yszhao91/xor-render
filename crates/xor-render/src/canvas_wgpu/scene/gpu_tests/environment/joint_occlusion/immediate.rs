//! 正规HDR文件冷Cook、真实Ready及换源DFG复用都走公开render联合图。
use super::*;

#[test]
#[ignore = "真实GPU：公开Canvas HDR Immediate＋M1冷/Ready/DFG复用与Default OFF逐字节一致"]
fn public_hdr_immediate_m1_cold_ready_and_dfg_reuse_match_default_off() {
    let (device, queue) = device(true);
    let a = fixtures::hdr_file();
    let b = fixtures::analytic(1024, fixtures::Field::Direction, 2);
    let mut pair = support::Pair::new(
        &device,
        &a,
        EnvironmentUpdatePolicy::Immediate,
        256 * 1024 * 1024,
    );
    let (cold, _) = pair.step(&device, &queue, "e41-hdr-m1-immediate-cold");
    let env = &cold.diagnostics.environment;
    pair.check(
        env.cook_required && env.dfg_cook_required && !env.ready,
        "Immediate首帧没有真正全Cook/DFG",
    );
    pair.check(
        env.source_uploaded_bytes == u64::from(a.width()) * u64::from(a.height()) * 8,
        "正规HDR Importer源未实际复制到生产GPU",
    );
    let (ready, _) = pair.step(&device, &queue, "e41-hdr-m1-immediate-ready");
    pair.check(
        ready.diagnostics.environment.ready && !ready.diagnostics.environment.cook_required,
        "真实首帧完成后未进入Ready",
    );
    let old_dfg = pair.on.scene.environment.test_outputs().unwrap().dfg;
    pair.source(&b);
    let (reuse, _) = pair.step(&device, &queue, "e41-hdr-m1-immediate-dfg-reuse");
    let env = &reuse.diagnostics.environment;
    pair.check(
        env.cook_required && !env.dfg_cook_required && env.recipe_count == 126,
        "换源不得重Cook已完成DFG或改变原126条复用recipes",
    );
    let new_dfg = pair.on.scene.environment.test_outputs().unwrap().dfg;
    pair.check(
        old_dfg.texture == new_dfg.texture && old_dfg.lease.same_allocation(&new_dfg.lease),
        "原DFG reuse必须同实际texture+allocation票据",
    );
    drop(old_dfg);
    drop(new_dfg);
    let (final_ready, _) = pair.step(&device, &queue, "e41-hdr-m1-immediate-updated-ready");
    pair.check(
        final_ready.diagnostics.environment.ready
            && final_ready
                .diagnostics
                .environment
                .memory
                .current_scratch_capacity_bytes
                == 0,
        "新源真实完成后scratch未退役",
    );
    let (scene, assets) = fixtures::scene(&b);
    let reference = super::super::state::fresh_unforced(
        &device,
        &queue,
        &scene,
        &assets,
        super::super::support::config(),
    );
    pair.failures.extend(comparison::compare(
        "e41-hdr-m1-immediate-fresh",
        &final_ready.capture,
        &reference,
    ));
    pair.finish("e41-hdr-m1-immediate-summary");
}
