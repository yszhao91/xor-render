//! 少1的额度由实际已创建Owner计量；先保两个版本，退役旧编码后同额度恢复。
use super::*;
use life_support::*;
#[test]
#[ignore = "实际GPU：真实PSO需求少1拒绝保旧，旧读者完成后同额度恢复与最后退款"]
fn typed_python_gpu_capacity_exact_budget_rejection_keeps_old_frames_and_recovers() {
    let context = base::context(false);
    let f = fixture::input(17, true);
    let label = "typed-python-capacity-budget";
    let mut probe = fixture::renderer(&context, &f);
    let first = capture::submit(
        pending(&mut probe, &context, &f.actual, true),
        &context,
        &format!("{label}-measured"),
    );
    let expected_a = reference(
        &context,
        &f,
        &f.reference,
        true,
        &format!("{label}-a-builtin"),
    );
    capture::equal_surface(&first, &expected_a);
    let p = probe.diagnostics().scene_programs.prepared_pipelines;
    let digest = f.programs[16].value.digest();
    let q = arcs(&probe)
        .iter()
        .filter(|o| o.program().digest() == digest)
        .map(|o| o.pipeline_count())
        .sum::<u32>();
    assert!(q > 0);
    drop(probe);
    let limit = p.checked_add(q.checked_mul(2).unwrap()).unwrap() - 1;
    let mut renderer = super::super::super::fixture::renderer(
        &context,
        0,
        SceneMsaaMode::Disabled,
        limit,
        &f.actual,
        &f.assets,
    );
    renderer.set_simulation_time_seconds(0.25).unwrap();
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let old = pending(&mut renderer, &context, &f.actual, true);
    let (assets_b, oracle_b) = edit(&f, 192);
    renderer.set_assets(&assets_b);
    let current = pending(&mut renderer, &context, &f.actual, true);
    let before = measure::owners(&renderer);
    let before_digest = super::super::super::fixture::digest(&renderer);
    let before_live = counter.live();
    let (assets_c, oracle_c) = edit(&f, 384);
    renderer.set_assets(&assets_c);
    let rejected = capture::encode(
        &mut renderer,
        &context,
        &super::super::super::fixture::requests(&f.actual),
    );
    let error = format!("{:?}", rejected.as_ref().err());
    fact(
        &format!("{label}-rejection"),
        serde_json::json!({"error":error,"measured_prepared":p,"measured_replacement":q,"limit":limit,"live":counter.live(),"digest":before_digest}),
    );
    assert!(
        matches!(rejected,Err(crate::canvas_wgpu::CanvasRenderError::SceneProgramBudgetExceeded {
        prepared_pipelines,requested_pipelines,max_pipelines
    }) if max_pipelines==limit && prepared_pipelines.checked_add(requested_pipelines)==Some(limit+1)),
        "{error}"
    );
    assert_eq!(
        super::super::super::fixture::digest(&renderer),
        before_digest
    );
    assert_eq!(counter.live(), before_live);
    assert_reused(&before, &measure::owners(&renderer), None);
    capture::equal_surface(
        &capture::submit(old, &context, &format!("{label}-held-a")),
        &expected_a,
    );
    let expected_b = reference(&context, &f, &oracle_b, true, &format!("{label}-b-builtin"));
    capture::equal_surface(
        &capture::submit(current, &context, &format!("{label}-held-b")),
        &expected_b,
    );
    let image = capture::submit(
        pending(&mut renderer, &context, &f.actual, true),
        &context,
        &format!("{label}-recovered"),
    );
    let expected_c = reference(&context, &f, &oracle_c, true, &format!("{label}-c-builtin"));
    capture::equal_surface(&image, &expected_c);
    support::visible(&image, 17);
    let final_pending = pending(&mut renderer, &context, &f.actual, true);
    drop(renderer);
    assert!(counter.live() > 0);
    capture::equal_surface(
        &capture::submit(final_pending, &context, &format!("{label}-final")),
        &expected_c,
    );
    assert_eq!(counter.live(), 0);
    fact(
        &format!("{label}-facts"),
        serde_json::json!({"measured_prepared":p,"measured_replacement":q,"limit":limit,
        "rejection":error,"installed_before_rejection":before_digest,"live_before_rejection":before_live,
        "recovered_same_limit":true,"visible_ids":17,"live_final":counter.live()}),
    );
}
