//! normal/LOD各一条真实COW→NoRender→取消恢复；缓存绝不复用各版GPU缓冲。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate, CanvasLayerMask};

pub(super) fn verify(
    context: &Arc<GpuContext>,
    other: &Arc<GpuContext>,
    initial: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    lod: bool,
) {
    let prefix = if lod {
        "e60-life-lod"
    } else {
        "e60-life-visible"
    };
    let config = f::config(lod, false);
    let mut actual = support::renderer(context, initial, assets, config);
    gates::initial(&mut actual, context, &format!("{prefix}-empty"));
    let (baseline, cold) = evidence::measure(
        &mut actual,
        context,
        initial,
        &format!("{prefix}-first"),
        true,
    );
    assert_eq!(cold.program_creation_delta, 1);
    assert_eq!(support::creations(&actual), 1);
    let program = support::program(&actual);
    assert!(program.same_context(context));
    let weak = program.downgrade();
    s::settle(&mut actual, context);
    gates::budget(
        context,
        initial,
        assets,
        &actual,
        &format!("{prefix}-admission"),
    );
    gates::mismatch(
        &mut actual,
        other,
        initial,
        &format!("{prefix}-wrong-context"),
    );
    let old = o::Owners::new(&actual);
    let old_args = f::words(context, &old.source.0, &format!("{prefix}-old-args-before"));
    let old_count = old.read_count(context, &format!("{prefix}-old-count-before"));
    let pending = f::encode(&mut actual, context, &data::views(initial, [3, 3])).unwrap();
    old.same(&actual);
    let mut scene = support::cow_scene(initial, 0);
    actual.set_scene(&scene);
    let replacement = f::encode(&mut actual, context, &data::views(&scene, [3, 3])).unwrap();
    let current_program = support::program(&actual);
    let same = program.same_program(&current_program);
    f::json(
        &format!("{prefix}-cow-identity"),
        serde_json::json!({
        "actual_same_context":current_program.same_context(context),"same_program":same,
        "same_three_pso_and_bgl":program.same_resources(&current_program),
        "program_creations":support::creations(&actual),
        "current_count_bytes":o::count(&actual).unwrap().buffer_sizes(),
        "claim":"旧命令按编码顺序先提交；七Buffer/source不能因缓存而原位复用"}),
    );
    old.replaced(&actual);
    assert!(same && program.same_resources(&current_program));
    assert_eq!(support::creations(&actual), 1);
    // 已安装B，仍须A→B按原宿主合同提交；绝不宣称支持任意逆序快照。
    f::equal(
        &format!("{prefix}-old-command"),
        &pending.submit(context),
        &baseline,
    );
    let image = replacement.submit(context);
    let mut fixed = f::renderer(context, &scene, assets, config, true);
    let reference = f::draw(&mut fixed, context, &data::views(&scene, [3, 3]));
    f::equal(&format!("{prefix}-new-command"), &image, &reference);
    evidence::equal_sources(&actual, &fixed, context, &format!("{prefix}-new-command"));
    packed::verify(&actual, context, &format!("{prefix}-new-command"));
    assert_eq!(
        f::words(context, &old.source.0, &format!("{prefix}-old-args-after")),
        old_args
    );
    assert_eq!(
        old.read_count(context, &format!("{prefix}-old-count-after")),
        old_count
    );
    drop((old, current_program));
    no_render(&mut actual, context, &format!("{prefix}-no-render"));
    let final_reference = cancel(
        &mut actual,
        context,
        &mut scene,
        assets,
        config,
        &format!("{prefix}-cancel"),
    );
    assert!(program.same_program(&support::program(&actual)));
    assert_eq!(
        support::creations(&actual),
        1,
        "同Context恢复继续用原真实程序"
    );
    drop(program);
    s::settle(&mut actual, context);
    let accounts = s::Ledgers::new(&actual);
    let reference_accounts = s::Ledgers::new(&fixed);
    let pending = f::encode(&mut actual, context, &data::views(&scene, [3, 3])).unwrap();
    drop((actual, fixed));
    accounts.save(&format!("{prefix}-command-held"));
    accounts.held(lod);
    // Weak仅观察程序bundle owner；真实wgpu命令另持PSO句柄，不推定bundle等同命令寿命。
    f::json(
        &format!("{prefix}-bundle-lifetime"),
        serde_json::json!({
        "bundle_alive_after_renderer_drop":weak.upgrade().is_some(),
        "claim":"命令内实际PSO寿命由下面真实提交图像证明；非bundle弱引用冒充"}),
    );
    f::equal(
        &format!("{prefix}-after-renderer-drop"),
        &pending.submit(context),
        &final_reference,
    );
    crate::canvas_wgpu::scene::gpu_tests::target_budget::support::wait(context.device());
    accounts.save(&format!("{prefix}-final-zero"));
    reference_accounts.save(&format!("{prefix}-fixed-final-zero"));
    accounts.zero();
    reference_accounts.zero();
    assert!(weak.upgrade().is_none(), "最后程序owner已释放");
}

fn no_render(renderer: &mut WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) {
    s::settle(renderer, context);
    let owners = o::Owners::new(renderer);
    let before = owners.read_count(context, &format!("{label}-before"));
    let program = support::program(renderer);
    let creations = support::creations(renderer);
    let frame = renderer.diagnostics().frame_index;
    let work = renderer.diagnostics().work;
    support::no_render(renderer, context);
    let after = owners.read_count(context, &format!("{label}-after"));
    f::json(
        label,
        serde_json::json!({"frame_before":frame,"frame_after":renderer.diagnostics().frame_index,
        "program_creations_before":creations,"program_creations_after":support::creations(renderer),
        "pure_read_tickets":renderer.upload_pool.test_last_read_resource_count(),
        "active_views":renderer.scene.draw_count_active_views,"last_rendered_work":renderer.diagnostics().work,
        "same_program":program.same_program(&support::program(renderer)),
        "claim":"NoRender不创建程序、不读取Count；work是最后实际Render历史而非本空帧"}),
    );
    assert_eq!(after, before);
    owners.same(renderer);
    assert!(program.same_program(&support::program(renderer)));
    assert_eq!(support::creations(renderer), creations);
    assert_eq!(renderer.diagnostics().frame_index, frame);
    assert_eq!(renderer.diagnostics().work, work);
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    assert!(renderer.scene.draw_count_active_views.iter().all(|v| !*v));
}

fn cancel(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    label: &str,
) -> f::Capture {
    s::settle(renderer, context);
    let old = o::Owners::new(renderer);
    let before = old.read_count(context, &format!("{label}-before"));
    let args = f::words(context, &old.source.0, &format!("{label}-args-before"));
    let program = support::program(renderer);
    scene.objects[1].layers = CanvasLayerMask::NONE;
    let revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: scene.objects[1].id.clone(),
                layers: Some(CanvasLayerMask::NONE),
                ..Default::default()
            }],
        })
        .unwrap();
    let canceled = f::encode(renderer, context, &data::views(scene, [3, 3])).unwrap();
    // 从encode到Drop之间没有submit/readback；这是实际上传全取消，不是已完成journal。
    drop(canceled);
    let pending_recovery = renderer.upload_pool.scene_recovery_pending();
    let (image, cost) = evidence::measure(
        renderer,
        context,
        scene,
        &format!("{label}-recovered"),
        true,
    );
    let after = old.read_count(context, &format!("{label}-after"));
    let after_args = f::words(context, &old.source.0, &format!("{label}-args-after"));
    f::json(
        label,
        serde_json::json!({"actual_pending_after_cancel":pending_recovery,
        "pending_after_recovery":renderer.upload_pool.scene_recovery_pending(),
        "same_program":program.same_program(&support::program(renderer)),
        "recovery_program_creation_delta":cost.program_creation_delta,
        "claim":"同Context全取消重建新source/七Buffer，保留原程序；无取消窗口观察提交"}),
    );
    assert!(pending_recovery);
    assert!(!renderer.upload_pool.scene_recovery_pending());
    assert_eq!(after, before);
    assert_eq!(after_args, args);
    old.replaced(renderer);
    assert!(program.same_program(&support::program(renderer)));
    assert_eq!(cost.program_creation_delta, 0);
    let mut fixed = f::renderer(context, scene, assets, config, true);
    let reference = f::draw(&mut fixed, context, &data::views(scene, [3, 3]));
    f::equal(label, &image, &reference);
    evidence::equal_sources(renderer, &fixed, context, label);
    reference
}
