//! 空首帧、纯预算拒绝与不同Context必须在程序创建/owner提交之前停止。
use super::*;

pub(super) fn initial(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) {
    support::empty_cache(renderer);
    let frame = renderer.diagnostics().frame_index;
    support::no_render(renderer, context);
    f::json(
        label,
        serde_json::json!({"program_creations":support::creations(renderer),
        "frame_index":renderer.diagnostics().frame_index,
        "pure_read_tickets":renderer.upload_pool.test_last_read_resource_count(),
        "current_count_owner":o::count(renderer).is_some(),"claim":"空首次帧没有Shader/BGL/PSO/Count创建"}),
    );
    support::empty_cache(renderer);
    assert_eq!(renderer.diagnostics().frame_index, frame);
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    assert!(o::count(renderer).is_none());
}

pub(super) fn budget(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    warm: &WgpuCanvasRenderer,
    label: &str,
) {
    let required = s::producer_budget(warm).used_bytes();
    let mut config = f::config(warm.scene.lod_enabled, false);
    if warm.scene.lod_enabled {
        config.mesh_lod_budget_bytes = required - 1;
    } else {
        config.visibility_budget_bytes = required - 1;
    }
    let mut constrained = support::renderer(context, scene, assets, config);
    let accounts = s::Ledgers::new(&constrained);
    let budget = s::producer_budget(&constrained);
    let before = budget.used_bytes();
    let error = f::encode(&mut constrained, context, &data::views(scene, [3, 3]))
        .err()
        .expect("真实费用差1必须前置拒绝");
    f::json(
        label,
        serde_json::json!({"warm_required":required,"actual_limit":budget.limit_bytes(),
        "used_before":before,"used_after":budget.used_bytes(),"error":error.to_string(),
        "program_creations":support::creations(&constrained),"current_owner":o::count(&constrained).is_some()}),
    );
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded { .. }
    ));
    support::empty_cache(&constrained);
    assert_eq!(budget.used_bytes(), before);
    assert!(o::count(&constrained).is_none());
    drop(constrained);
    crate::canvas_wgpu::scene::gpu_tests::target_budget::support::wait(context.device());
    accounts.save(&format!("{label}-final-zero"));
    accounts.zero();
}

pub(super) fn mismatch(
    renderer: &mut WgpuCanvasRenderer,
    other: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
) {
    let owners = o::Owners::new(renderer);
    let frame = renderer.diagnostics().frame_index;
    let before = support::creations(renderer);
    let error = f::encode(renderer, other, &data::views(scene, [3, 3]))
        .err()
        .expect("不同闭合Context必须拒绝");
    f::json(
        label,
        serde_json::json!({"error":error.to_string(),"frame_before":frame,
        "frame_after":renderer.diagnostics().frame_index,"creations_before":before,
        "creations_after":support::creations(renderer),"program_matches_wrong_context":support::program(renderer).same_context(other)}),
    );
    assert_eq!(
        error,
        crate::canvas_wgpu::CanvasRenderError::GpuContextMismatch
    );
    assert_eq!(renderer.diagnostics().frame_index, frame);
    assert_eq!(support::creations(renderer), before);
    assert!(!support::program(renderer).same_context(other));
    owners.same(renderer);
}

pub(super) fn fixed_fallback(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut actual = support::renderer(context, scene, assets, f::config(false, false));
    let mut reference = f::renderer(context, scene, assets, f::config(false, false), true);
    initial(&mut actual, context, "e60-fixed-empty");
    let a = f::draw(&mut actual, context, &data::views(scene, [3, 3]));
    let b = f::draw(&mut reference, context, &data::views(scene, [3, 3]));
    f::json(
        "e60-fixed-fallback",
        serde_json::json!({"actual_diagnostics":actual.diagnostics(),
        "count_support":format!("{:?}",context.indexed_indirect_count_support()),
        "program_creations":support::creations(&actual),"performance":"NOT_APPLICABLE: Count未获准"}),
    );
    f::equal("e60-fixed-fallback", &a, &b);
    evidence::equal_sources(&actual, &reference, context, "e60-fixed-fallback");
    support::empty_cache(&actual);
    assert!(o::count(&actual).is_none());
    assert_eq!(
        actual
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls,
        0
    );
    assert!(actual.diagnostics().work.multi_draw_indexed_indirect_calls > 0);
}
