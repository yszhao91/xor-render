//! exact/少1只签已warm真实Scene上的Post候选窗口，不冒整Builder/RSS峰值。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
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
    drop(capture::run(
        &mut renderer,
        context,
        p,
        "quota-warm-surface",
        false,
        0,
    ));
    fixture::settle(&mut renderer, context);
    let requests = fixture::requests(&renderer, false);
    let views = super::super::super::view_plan::resolve(&renderer, &requests, fixture::EXTENT);
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let surface_live = counter.live();
    assert!(surface_live > 0);
    let prepared = renderer.diagnostics().scene_programs.prepared_pipelines;
    let other = prepared.checked_sub(surface_live).unwrap();
    assert!(prepared < 128);
    let budget = renderer.scene.target_budget.clone();
    let before = budget.used_bytes();
    let source = p.post.program.as_ref().unwrap().post_process().unwrap();
    let pool = fixture::pool(&renderer);
    renderer.scene.config.scene_optional_pipeline_limit = prepared;
    // 原生同步验收等待原异步准入核完成，再检查同一候选的PSO/显存额度。
    let error = match pollster::block_on(renderer.scene.plan_author_post(
        Some(context.clone()),
        Some(source),
        &views,
        fixture::EXTENT,
    )) {
        Err(e) => e,
        Ok(_) => panic!("同Scene Surface+Post不能越过原总PSO额度"),
    };
    assert!(
        matches!(error,CanvasRenderError::SceneProgramBudgetExceeded {prepared_pipelines,requested_pipelines:1,max_pipelines} if prepared_pipelines==prepared&&max_pipelines==prepared)
    );
    assert_eq!(counter.live(), surface_live);
    assert_eq!(budget.used_bytes(), before);
    assert_eq!(fixture::pool(&renderer), pool);
    renderer.scene.config.scene_optional_pipeline_limit = prepared + 1;
    let candidate = pollster::block_on(renderer.scene.plan_author_post(
        Some(context.clone()),
        Some(source),
        &views,
        fixture::EXTENT,
    ))
    .unwrap();
    assert_eq!(counter.live(), surface_live + 1);
    let delta = budget.used_bytes() - before;
    let stride = 48u64.div_ceil(u64::from(
        context
            .device()
            .limits()
            .min_uniform_buffer_offset_alignment,
    )) * u64::from(
        context
            .device()
            .limits()
            .min_uniform_buffer_offset_alignment,
    );
    assert_eq!(
        delta,
        8 * u64::from(fixture::EXTENT[0]) * u64::from(fixture::EXTENT[1]) + stride * 16
    );
    drop(candidate);
    assert_eq!(counter.live(), surface_live);
    assert_eq!(budget.used_bytes(), before);
    // 原TargetPool只有当前main附件，不能借安全GC退款凑成假少1正控。
    assert_eq!(renderer.scene.target_pool.snapshot().idle_bytes, 0);
    let exact = budget
        .reserve(budget.limit_bytes() - before - delta)
        .unwrap();
    let candidate = pollster::block_on(renderer.scene.plan_author_post(
        Some(context.clone()),
        Some(source),
        &views,
        fixture::EXTENT,
    ))
    .unwrap();
    assert_eq!(budget.used_bytes(), budget.limit_bytes());
    assert_eq!(counter.live(), surface_live + 1);
    drop(candidate);
    drop(exact);
    assert_eq!(budget.used_bytes(), before);
    assert_eq!(counter.live(), surface_live);
    let short = budget
        .reserve(budget.limit_bytes() - before - delta + 1)
        .unwrap();
    let held = budget.used_bytes();
    let error = match pollster::block_on(renderer.scene.plan_author_post(
        Some(context.clone()),
        Some(source),
        &views,
        fixture::EXTENT,
    )) {
        Err(e) => e,
        Ok(_) => panic!("Post实际候选缺1字节必须拒绝"),
    };
    assert!(matches!(
        error,
        CanvasRenderError::GpuResourceBudgetExceeded { .. }
    ));
    assert_eq!(budget.used_bytes(), held);
    assert_eq!(counter.live(), surface_live);
    assert_eq!(fixture::pool(&renderer), pool);
    drop(short);
    assert_eq!(budget.used_bytes(), before);
    renderer.scene.config.scene_optional_pipeline_limit = 128;
    fixture::set_post(&mut renderer, p, true, true);
    drop(capture::run(
        &mut renderer,
        context,
        p,
        "quota-actual-post",
        false,
        0,
    ));
    fixture::settle(&mut renderer, context);
    assert_eq!(counter.live(), surface_live + 1);
    p.record("joint-admission",json!({"original_limit":128,"surface_author_live":surface_live,"other_prepared":other,"exact_joint_psos":prepared+1,"post_candidate_logical_bytes":delta,"candidate_exact_and_minus_one":true,"builder_peak_proven":false,"pool_before":pool,"actual_post_counter":counter.live()}));
    drop(renderer);
    super::super::fixture::wait(context, None);
    assert_eq!(counter.live(), 0);
    assert_eq!(budget.used_bytes(), 0);
}
