//! 按同renderer编码序提交；旧源/新源实际不同allocation，取消恢复不换旧已提交图。
use super::*;

pub(super) fn verify(
    mut renderer: WgpuCanvasRenderer,
    context: Arc<GpuContext>,
    mut scene: CanvasSceneSnapshot,
    assets: RenderAssetSnapshot,
    requests: Vec<RenderCanvasRequest>,
) {
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.rotation_xyzw = [0.0, 0.0, 0.0, 1.0];
    scene.environment.intensity = 1.0;
    renderer.set_scene(&scene);
    renderer.set_assets(&assets);
    let baseline = fixture::draw(
        &mut renderer,
        &context,
        &requests,
        "e63-sky-lifetime-baseline",
    );
    let budget = renderer.scene.environment.test_budget();
    let old = renderer
        .scene
        .sky_bindings
        .as_ref()
        .unwrap()
        .test_resources();
    let before_no_render = renderer.diagnostics().frame_index;
    let before_capacity = budget.used_bytes();
    let no_render = super::super::scene_msaa::fixture::encode(
        &mut renderer,
        &context,
        fixture::EXTENT,
        &[],
        1,
        true,
        false,
    )
    .unwrap();
    drop(no_render);
    let after = renderer
        .scene
        .sky_bindings
        .as_ref()
        .unwrap()
        .test_resources();
    assert_eq!(old.0, after.0);
    assert!(old.1.source.lease.same_allocation(&after.1.source.lease));
    assert_eq!(before_no_render, renderer.diagnostics().frame_index);
    // NoRender仍可回收已完成Cook/上传票据；验证无新收费，不阻止合法退款。
    assert!(
        budget.used_bytes() <= before_capacity,
        "NoRender不能新增环境分配"
    );
    drop(after);
    let old_id = old.1.source.lease.allocation_identity();
    let pending_old = fixture::encode(&mut renderer, &context, &requests);
    renderer.set_assets(&fixture::assets(2));
    let pending_new = fixture::encode(&mut renderer, &context, &requests);
    let new = renderer
        .scene
        .sky_bindings
        .as_ref()
        .unwrap()
        .test_resources();
    assert!(!old.1.source.lease.same_allocation(&new.1.source.lease));
    let held_live = budget.used_bytes();
    assert!(held_live >= old.1.source.lease.bytes() + new.1.source.lease.bytes());
    let a = pending_old.submit(&context);
    fixture::save("e63-sky-old-command", &a);
    assert_eq!(a.output, baseline.output);
    assert_eq!(a.hdr, baseline.hdr);
    let b = pending_new.submit(&context);
    fixture::save("e63-sky-new-command", &b);
    assert_eq!(b.output, baseline.output);
    assert_eq!(b.hdr, baseline.hdr);
    drop(old);
    let stable = fixture::draw(
        &mut renderer,
        &context,
        &requests,
        "e63-sky-replacement-stable",
    );
    assert_eq!(stable.hdr, baseline.hdr);
    scene.environment.intensity = 3.0;
    renderer.set_scene(&scene);
    let cancelled = fixture::encode(&mut renderer, &context, &requests);
    drop(cancelled);
    let recovered = fixture::draw(
        &mut renderer,
        &context,
        &requests,
        "e63-sky-cancel-recovery",
    );
    let source = renderer
        .scene
        .environment
        .test_outputs()
        .unwrap()
        .source_cube
        .unwrap();
    reference::verify(
        &context,
        &source,
        &recovered,
        &requests,
        0.0,
        3.0,
        "e63-sky-cancel-recovery",
    );
    super::super::image::save("e63-sky-lifetime", "json", &serde_json::to_vec_pretty(&serde_json::json!({"old_allocation":format!("{old_id:?}"),"new_allocation":format!("{:?}", new.1.source.lease.allocation_identity()),"held_live_capacity_bytes":held_live,"source_capacity_bytes":source.lease.bytes(),"ready_memory":renderer.diagnostics().environment.memory,"ordering":"A encode; B encode; A submit; B submit","memory_semantics":"logical allocated bytes, not VRAM"})).unwrap());
    drop(source);
    drop(new);
    drop(renderer);
    assert_eq!(
        budget.used_bytes(),
        0,
        "最后背景/环境/编码/observer票据退出后同账本归零"
    );
}
